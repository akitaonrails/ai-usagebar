// Runs the ai-usagebar binary for the top-bar indicator and the desktop widget.

import GLib from 'gi://GLib';
import Gio from 'gi://Gio';

const REFRESH_TIMEOUT_SECS = 60;

// One subprocess slot: at most one run in flight, a request made meanwhile
// remembered and run once it settles, and a superseded or timed-out run never
// painted. See runJob.
export function newJob() {
    return {busy: false, pending: false, token: 0, timeoutId: 0, cancellable: null, proc: null};
}

export function resolveBinary(settings) {
    const configured = settings.get_string('binary-path');
    if (configured && GLib.file_test(configured, GLib.FileTest.IS_EXECUTABLE))
        return configured;
    const onPath = GLib.find_program_in_path('ai-usagebar');
    if (onPath)
        return onPath;
    const cargo = `${GLib.get_home_dir()}/.cargo/bin/ai-usagebar`;
    if (GLib.file_test(cargo, GLib.FileTest.IS_EXECUTABLE))
        return cargo;
    return 'ai-usagebar';
}

// Spawn `argv` in `job`'s slot (see newJob). Nothing is spawned or painted once
// `isDestroyed()` is true. `handlers.done(out, err, ok)`
// receives a finished, current run's output; `handlers.failed(short,
// detail)` a spawn failure, a timeout, or output that could not be read;
// `handlers.again()` re-requests a run that was asked for while busy.
export function runJob(job, argv, handlers, isDestroyed) {
    if (isDestroyed())
        return;
    if (job.busy) {
        job.pending = true;
        return;
    }
    job.busy = true;
    const token = ++job.token;
    const cancellable = new Gio.Cancellable();
    job.cancellable = cancellable;
    // Run whatever was requested while we were busy — never after
    // destroy, where it would spawn into a torn-down indicator.
    const again = () => {
        if (job.pending && !isDestroyed()) {
            job.pending = false;
            handlers.again();
        }
    };

    let proc;
    try {
        proc = new Gio.Subprocess({
            argv,
            flags: Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_PIPE,
        });
        proc.init(cancellable);
    } catch (e) {
        job.busy = false;
        job.cancellable = null;
        job.pending = false;
        handlers.failed(`could not run "${argv[0]}"`, String(e));
        return;
    }
    job.proc = proc;

    let timedOut = false;
    const timeoutId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, REFRESH_TIMEOUT_SECS, () => {
        timedOut = true;
        if (job.timeoutId === timeoutId)
            job.timeoutId = 0;
        try {
            proc.force_exit();
        } catch (e) {}
        cancellable.cancel();
        if (job.token === token) {
            job.busy = false;
            handlers.failed('ai-usagebar took too long', `timed out after ${REFRESH_TIMEOUT_SECS}s`);
            // Do not strand a request that arrived while this one hung.
            again();
        }
        return GLib.SOURCE_REMOVE;
    });
    job.timeoutId = timeoutId;

    const cleanup = () => {
        if (job.timeoutId === timeoutId) {
            GLib.source_remove(timeoutId);
            job.timeoutId = 0;
        }
        if (job.cancellable === cancellable)
            job.cancellable = null;
        if (job.proc === proc)
            job.proc = null;
    };

    proc.communicate_utf8_async(null, cancellable, (p, res) => {
        // A superseded attempt must not paint: its output belongs to
        // whatever was selected when it started.
        const current = job.token === token && !isDestroyed();
        if (current)
            job.busy = false;
        try {
            const [, out, err] = p.communicate_utf8_finish(res);
            cleanup();
            if (timedOut || !current)
                return;
            handlers.done(out || '', err || '', p.get_successful());
        } catch (e) {
            cleanup();
            if (current && !(e instanceof GLib.Error &&
                  e.matches(Gio.IOErrorEnum, Gio.IOErrorEnum.CANCELLED)) && !timedOut)
                handlers.failed('could not read the output', String(e));
        } finally {
            if (current)
                again();
        }
    });
}

export function stopJob(job) {
    job.pending = false;
    if (job.timeoutId) {
        GLib.source_remove(job.timeoutId);
        job.timeoutId = 0;
    }
    if (job.cancellable)
        job.cancellable.cancel();
    if (job.proc) {
        try {
            job.proc.force_exit();
        } catch (e) {}
        job.proc = null;
    }
}
