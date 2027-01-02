/* eslint-disable */
import { getLocale, experimentalStaticLocale } from "../runtime.js"

/** @typedef {import('../runtime.js').LocalizedString} LocalizedString */
/** @typedef {{}} _10_MinutesInputs */
/** @typedef {{}} _12_HourInputs */
/** @typedef {{}} _15_MinutesInputs */
/** @typedef {{}} _1_HourInputs */
/** @typedef {{}} _1_MinuteInputs */
/** @typedef {{}} _24_HourInputs */
/** @typedef {{}} _30_MinutesInputs */
/** @typedef {{}} _5_HourInputs */
/** @typedef {{}} _5_MinutesInputs */
/** @typedef {{}} AboutInputs */
/** @typedef {{}} About_Summary_Menu_BarInputs */
/** @typedef {{}} About_Summary_TrayInputs */
/** @typedef {{}} AccountsInputs */
/** @typedef {{}} ActivityInputs */
/** @typedef {{}} Add_AccountInputs */
/** @typedef {{}} Add_Claude_Code_AccountInputs */
/** @typedef {{}} Add_Claude_Desktop_AccountInputs */
/** @typedef {{}} Add_Codex_AccountInputs */
/** @typedef {{}} Add_One_To_Track_UsageInputs */
/** @typedef {{}} Alert_ThresholdInputs */
/** @typedef {{}} Alert_Threshold_HintInputs */
/** @typedef {{}} AlertsInputs */
/** @typedef {{}} All_ProvidersInputs */
/** @typedef {{}} All_Providers_HintInputs */
/** @typedef {{}} Always_ShowInputs */
/** @typedef {{}} Always_Show_PacingInputs */
/** @typedef {{}} Always_Show_Pacing_HintInputs */
/** @typedef {{}} Always_VisibleInputs */
/** @typedef {{}} Antigravity_Not_RunningInputs */
/** @typedef {{}} Antigravity_Start_HintInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Api_Key_CheckingInputs */
/** @typedef {{}} Api_Key_Checking_ShortInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Api_Key_Dialog_TitleInputs */
/** @typedef {{}} Api_Key_Keychain_HintInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Api_Key_No_AnswerInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Api_Key_RejectedInputs */
/** @typedef {{}} Api_Key_SaveInputs */
/** @typedef {{}} Api_Key_Stored_NoteInputs */
/** @typedef {{}} Api_KeysInputs */
/** @typedef {{}} App_IconInputs */
/** @typedef {{}} AppearanceInputs */
/** @typedef {{}} AutoInputs */
/** @typedef {{}} AutomaticInputs */
/** @typedef {{}} AvailableInputs */
/** @typedef {{ count: NonNullable<unknown> }} Available_MoreInputs */
/** @typedef {{}} Available_ResetInputs */
/** @typedef {{}} Available_ResetsInputs */
/** @typedef {{}} Available_SingularInputs */
/** @typedef {{}} BackInputs */
/** @typedef {{}} BalanceInputs */
/** @typedef {{}} Bugs_Provider_Requests_IdeasInputs */
/** @typedef {{}} CachedInputs */
/** @typedef {{}} Can_T_Reach_The_ServerInputs */
/** @typedef {{}} CancelInputs */
/** @typedef {{}} ChartInputs */
/** @typedef {{}} Check_For_UpdatesInputs */
/** @typedef {{}} Check_For_Updates_SettingInputs */
/** @typedef {{}} Check_NowInputs */
/** @typedef {{}} Check_Now_LowercaseInputs */
/** @typedef {{}} CheckingInputs */
/** @typedef {{}} Checking_For_UpdatesInputs */
/** @typedef {{}} Choose_What_S_Visible_And_WhereInputs */
/** @typedef {{}} ClassicInputs */
/** @typedef {{}} Clear_ShortcutInputs */
/** @typedef {{}} Click_Again_To_ConfirmInputs */
/** @typedef {{}} Click_To_Record_A_ShortcutInputs */
/** @typedef {{}} CloseInputs */
/** @typedef {{}} Connection_Retry_HintInputs */
/** @typedef {{}} Copied_To_ClipboardInputs */
/** @typedef {{}} Copy_As_ImageInputs */
/** @typedef {{}} Copy_Image_FailedInputs */
/** @typedef {{}} Couldn_T_Load_UsageInputs */
/** @typedef {{}} Couldn_T_Read_Local_FilesInputs */
/** @typedef {{}} Couldn_T_Read_Usage_DataInputs */
/** @typedef {{}} Couldn_T_UpdateInputs */
/** @typedef {{}} Couldnt_CheckInputs */
/** @typedef {{}} Couldnt_Check_For_Updates_TitleInputs */
/** @typedef {{}} Couldnt_Update_TitleInputs */
/** @typedef {{}} CountdownInputs */
/** @typedef {{}} Credit_BalanceInputs */
/** @typedef {{}} CreditsInputs */
/** @typedef {{}} Current_UsageInputs */
/** @typedef {{}} CustomizeInputs */
/** @typedef {{}} Customize_Prompt_HintInputs */
/** @typedef {{}} Customize_ProvidersInputs */
/** @typedef {{}} DarkInputs */
/** @typedef {{}} DashboardInputs */
/** @typedef {{}} Date_UnavailableInputs */
/** @typedef {{ day: NonNullable<unknown>, time: NonNullable<unknown> }} Day_AtInputs */
/** @typedef {{ days: NonNullable<unknown> }} Days_AgoInputs */
/** @typedef {{}} Decrease_Popover_WidthInputs */
/** @typedef {{}} Default_AccountInputs */
/** @typedef {{}} Detect_ProvidersInputs */
/** @typedef {{}} Development_BuildInputs */
/** @typedef {{}} DismissInputs */
/** @typedef {{}} DownloadingInputs */
/** @typedef {{}} Downloading_New_VersionInputs */
/** @typedef {{ version: NonNullable<unknown> }} Downloading_UpdateInputs */
/** @typedef {{}} Drag_Metrics_HereInputs */
/** @typedef {{}} Error_Recovery_HintInputs */
/** @typedef {{}} Estimated_Goal_NowInputs */
/** @typedef {{}} EstimatingInputs */
/** @typedef {{}} Exact_TimeInputs */
/** @typedef {{}} ExpiredInputs */
/** @typedef {{}} Extra_UsageInputs */
/** @typedef {{}} For_Menu_BarInputs */
/** @typedef {{}} GeneralInputs */
/** @typedef {{}} Global_ShortcutInputs */
/** @typedef {{}} Global_Shortcut_HintInputs */
/** @typedef {{}} Goal_NowInputs */
/** @typedef {{}} Hide_KeyInputs */
/** @typedef {{}} Hide_RowInputs */
/** @typedef {{}} HighestInputs */
/** @typedef {{ hours: NonNullable<unknown> }} Hours_AgoInputs */
/** @typedef {{ title: NonNullable<unknown> }} Incident_ActiveInputs */
/** @typedef {{}} Increase_Popover_WidthInputs */
/** @typedef {{}} InstallInputs */
/** @typedef {{}} Install_UpdateInputs */
/** @typedef {{}} InstallingInputs */
/** @typedef {{}} Installing_New_VersionInputs */
/** @typedef {{ version: NonNullable<unknown> }} Installing_VersionInputs */
/** @typedef {{}} Just_NowInputs */
/** @typedef {{}} LanguageInputs */
/** @typedef {{}} LaterInputs */
/** @typedef {{ version: NonNullable<unknown> }} Latest_VersionInputs */
/** @typedef {{}} Launch_At_LoginInputs */
/** @typedef {{}} Layout_BarsInputs */
/** @typedef {{}} Layout_Bars_SeparateInputs */
/** @typedef {{}} Layout_Gauges_CondensedInputs */
/** @typedef {{}} Layout_MenuInputs */
/** @typedef {{}} Layout_Menu_HintInputs */
/** @typedef {{}} Layout_Numbers_Condensed_SeparateInputs */
/** @typedef {{}} Layout_Numbers_One_LineInputs */
/** @typedef {{ name: NonNullable<unknown> }} Layout_PresetInputs */
/** @typedef {{}} LeftInputs */
/** @typedef {{}} LicenseInputs */
/** @typedef {{}} LightInputs */
/** @typedef {{ exact: NonNullable<unknown> }} Limit_AtInputs */
/** @typedef {{ duration: NonNullable<unknown> }} Limit_InInputs */
/** @typedef {{}} Limit_ReachedInputs */
/** @typedef {{}} LogosInputs */
/** @typedef {{}} Looking_For_Newer_ReleaseInputs */
/** @typedef {{}} Mcp_ToolsInputs */
/** @typedef {{}} MenuInputs */
/** @typedef {{}} Menu_BarInputs */
/** @typedef {{}} Menu_Bar_Short_NameInputs */
/** @typedef {{}} Menu_Bar_Short_Name_HintInputs */
/** @typedef {{}} Menu_Bar_ShowsInputs */
/** @typedef {{}} Menu_Bar_Shows_HintInputs */
/** @typedef {{}} Metric_PluralInputs */
/** @typedef {{}} Metric_SingularInputs */
/** @typedef {{ minutes: NonNullable<unknown> }} Minutes_AgoInputs */
/** @typedef {{}} Mit_License_SummaryInputs */
/** @typedef {{}} MonthlyInputs */
/** @typedef {{}} Monthly_LowercaseInputs */
/** @typedef {{}} MoreInputs */
/** @typedef {{}} NativeInputs */
/** @typedef {{}} Needs_Api_Key_HintInputs */
/** @typedef {{}} New_UpdateInputs */
/** @typedef {{}} New_Version_ReadyInputs */
/** @typedef {{}} New_Version_UninstallableInputs */
/** @typedef {{}} Next_ProviderInputs */
/** @typedef {{ duration: NonNullable<unknown> }} Next_Update_InInputs */
/** @typedef {{}} No_AnswerInputs */
/** @typedef {{}} No_Api_KeyInputs */
/** @typedef {{}} No_Details_GivenInputs */
/** @typedef {{}} No_Providers_DetectedInputs */
/** @typedef {{}} No_Providers_EnabledInputs */
/** @typedef {{}} No_Providers_Enabled_HintInputs */
/** @typedef {{}} No_Providers_ShownInputs */
/** @typedef {{}} No_Usage_Or_Balance_Data_YetInputs */
/** @typedef {{}} NoneInputs */
/** @typedef {{}} Not_Checked_YetInputs */
/** @typedef {{}} Not_Signed_InInputs */
/** @typedef {{}} NotificationsInputs */
/** @typedef {{}} Notify_MeInputs */
/** @typedef {{}} NowInputs */
/** @typedef {{}} OffInputs */
/** @typedef {{}} OkInputs */
/** @typedef {{}} OnInputs */
/** @typedef {{}} On_DemandInputs */
/** @typedef {{}} OpenInputs */
/** @typedef {{}} Open_CustomizeInputs */
/** @typedef {{ owner: NonNullable<unknown> }} Open_Source_ByInputs */
/** @typedef {{}} Open_TuiInputs */
/** @typedef {{}} Open_Tui_Settings_To_Sign_InInputs */
/** @typedef {{}} OptionsInputs */
/** @typedef {{ percent: NonNullable<unknown> }} Pace_By_ResetInputs */
/** @typedef {{ duration: NonNullable<unknown> }} Pace_Shows_After_FirstInputs */
/** @typedef {{ percent: NonNullable<unknown> }} Percent_LeftInputs */
/** @typedef {{ percent: NonNullable<unknown> }} Percent_Left_At_ResetInputs */
/** @typedef {{ percent: NonNullable<unknown> }} Percent_Over_PaceInputs */
/** @typedef {{ percent: NonNullable<unknown> }} Percent_SpareInputs */
/** @typedef {{ percent: NonNullable<unknown> }} Percent_UsedInputs */
/** @typedef {{}} Popover_StyleInputs */
/** @typedef {{}} Popover_Style_HintInputs */
/** @typedef {{}} Popover_WidthInputs */
/** @typedef {{}} Popover_Width_HintInputs */
/** @typedef {{}} PreferencesInputs */
/** @typedef {{}} Press_KeysInputs */
/** @typedef {{}} Press_Keys_EllipsisInputs */
/** @typedef {{}} ProviderInputs */
/** @typedef {{}} Provider_Add_KeyInputs */
/** @typedef {{}} Provider_EnableInputs */
/** @typedef {{}} Provider_Is_UnavailableInputs */
/** @typedef {{}} Provider_OffInputs */
/** @typedef {{}} Provider_Off_ReadyInputs */
/** @typedef {{}} Provider_Open_AppInputs */
/** @typedef {{}} Provider_ReadyInputs */
/** @typedef {{}} Provider_Sign_InInputs */
/** @typedef {{}} ProvidersInputs */
/** @typedef {{}} QuattroInputs */
/** @typedef {{}} QuitInputs */
/** @typedef {{}} Quota_AlertsInputs */
/** @typedef {{}} Quota_Alerts_HintInputs */
/** @typedef {{}} Rate_Limit_ResetsInputs */
/** @typedef {{ version: NonNullable<unknown> }} Ready_To_InstallInputs */
/** @typedef {{}} Recent_ModelsInputs */
/** @typedef {{}} RefreshInputs */
/** @typedef {{}} Refresh_EveryInputs */
/** @typedef {{}} Refresh_Interval_HintInputs */
/** @typedef {{}} Refresh_NowInputs */
/** @typedef {{}} Refresh_To_Detect_HintInputs */
/** @typedef {{ amount: NonNullable<unknown>, exact: NonNullable<unknown> }} Regenerates_AtInputs */
/** @typedef {{ amount: NonNullable<unknown>, duration: NonNullable<unknown> }} Regenerates_InInputs */
/** @typedef {{}} Release_NotesInputs */
/** @typedef {{}} Remind_Me_LaterInputs */
/** @typedef {{}} ReorderInputs */
/** @typedef {{}} Report_IssueInputs */
/** @typedef {{}} ResetInputs */
/** @typedef {{}} Reset_All_CustomizationInputs */
/** @typedef {{}} Reset_TimesInputs */
/** @typedef {{}} Reset_Times_HintInputs */
/** @typedef {{}} ResetsInputs */
/** @typedef {{ exact: NonNullable<unknown> }} Resets_AtInputs */
/** @typedef {{ duration: NonNullable<unknown> }} Resets_InInputs */
/** @typedef {{}} Restore_Popover_WidthInputs */
/** @typedef {{ duration: NonNullable<unknown> }} Retrying_Automatically_InInputs */
/** @typedef {{}} Same_Readings_PowerInputs */
/** @typedef {{}} SessionInputs */
/** @typedef {{}} Set_Global_ShortcutInputs */
/** @typedef {{}} SettingsInputs */
/** @typedef {{}} Shortcut_Recording_HintInputs */
/** @typedef {{}} ShowInputs */
/** @typedef {{}} Show_Expiry_DatesInputs */
/** @typedef {{}} Show_KeyInputs */
/** @typedef {{}} Show_LessInputs */
/** @typedef {{}} Show_MoreInputs */
/** @typedef {{}} Show_On_DemandInputs */
/** @typedef {{}} Show_Usage_AsInputs */
/** @typedef {{}} Show_Usage_As_HintInputs */
/** @typedef {{ issuer: NonNullable<unknown> }} Sign_In_AskingInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Sign_In_Cli_MissingInputs */
/** @typedef {{}} Sign_In_Code_ExpiredInputs */
/** @typedef {{}} Sign_In_CopiedInputs */
/** @typedef {{}} Sign_In_CopyInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Sign_In_Custom_PathInputs */
/** @typedef {{}} Sign_In_DeniedInputs */
/** @typedef {{ account: NonNullable<unknown> }} Sign_In_Device_OffInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Sign_In_Dialog_TitleInputs */
/** @typedef {{ provider: NonNullable<unknown> }} Sign_In_DoneInputs */
/** @typedef {{}} Sign_In_Enter_CodeInputs */
/** @typedef {{}} Sign_In_ExpiredInputs */
/** @typedef {{ time: NonNullable<unknown> }} Sign_In_Expires_InInputs */
/** @typedef {{}} Sign_In_FailedInputs */
/** @typedef {{}} Sign_In_FetchingInputs */
/** @typedef {{}} Sign_In_New_CodeInputs */
/** @typedef {{}} Sign_In_No_AnswerInputs */
/** @typedef {{}} Sign_In_Open_PageInputs */
/** @typedef {{ account: NonNullable<unknown> }} Sign_In_To_Track_UsageInputs */
/** @typedef {{}} Sign_In_Try_AgainInputs */
/** @typedef {{}} Sign_In_Use_TerminalInputs */
/** @typedef {{}} Sign_In_WaitingInputs */
/** @typedef {{ account: NonNullable<unknown> }} Sign_In_With_AccountInputs */
/** @typedef {{}} Source_CodeInputs */
/** @typedef {{}} Source_On_GithubInputs */
/** @typedef {{}} StaleInputs */
/** @typedef {{}} StarInputs */
/** @typedef {{}} Star_For_Menu_BarInputs */
/** @typedef {{}} Start_At_LoginInputs */
/** @typedef {{}} Startup_Appearance_And_MoreInputs */
/** @typedef {{}} StatusInputs */
/** @typedef {{ style: NonNullable<unknown> }} Switch_To_StyleInputs */
/** @typedef {{}} SystemInputs */
/** @typedef {{}} ThemeInputs */
/** @typedef {{}} This_BuildInputs */
/** @typedef {{}} TierInputs */
/** @typedef {{}} Time_FormatInputs */
/** @typedef {{}} Time_Format_HintInputs */
/** @typedef {{ time: NonNullable<unknown> }} Today_AtInputs */
/** @typedef {{ time: NonNullable<unknown> }} Tomorrow_AtInputs */
/** @typedef {{}} Too_Many_RequestsInputs */
/** @typedef {{}} Try_AgainInputs */
/** @typedef {{}} Try_Again_LowercaseInputs */
/** @typedef {{}} Try_Refresh_In_A_BitInputs */
/** @typedef {{}} Try_Refresh_In_A_MinuteInputs */
/** @typedef {{}} Turn_On_A_Provider_In_CustomizeInputs */
/** @typedef {{}} Turn_One_On_In_CustomizeInputs */
/** @typedef {{}} UnavailableInputs */
/** @typedef {{}} UnstarInputs */
/** @typedef {{}} Unstar_From_Menu_BarInputs */
/** @typedef {{}} Up_To_2_Stars_Per_ProviderInputs */
/** @typedef {{ ago: NonNullable<unknown> }} Up_To_Date_CheckedInputs */
/** @typedef {{}} UpdateInputs */
/** @typedef {{}} Update_AvailableInputs */
/** @typedef {{ version: NonNullable<unknown> }} Update_Available_StatusInputs */
/** @typedef {{}} Update_Available_TitleInputs */
/** @typedef {{ version: NonNullable<unknown> }} Update_Available_UninstallableInputs */
/** @typedef {{}} Update_Check_No_AnswerInputs */
/** @typedef {{ what: NonNullable<unknown>, error: NonNullable<unknown> }} Update_Failed_With_ErrorInputs */
/** @typedef {{}} Update_WordInputs */
/** @typedef {{}} Updated_Just_NowInputs */
/** @typedef {{ minutes: NonNullable<unknown> }} Updated_Minutes_AgoInputs */
/** @typedef {{}} UpdatesInputs */
/** @typedef {{}} Updates_HintInputs */
/** @typedef {{}} UpdatingInputs */
/** @typedef {{}} UsageInputs */
/** @typedef {{}} Usage_And_Balance_HeadingInputs */
/** @typedef {{}} Usage_And_Balance_SubtitleInputs */
/** @typedef {{}} Usage_And_Balance_TitleInputs */
/** @typedef {{}} Usage_By_PeriodInputs */
/** @typedef {{}} Usage_DisplayInputs */
/** @typedef {{}} Usage_GoalInputs */
/** @typedef {{}} Usage_Goal_HintInputs */
/** @typedef {{}} Usage_UnavailableInputs */
/** @typedef {{}} UsedInputs */
/** @typedef {{}} Used_LowercaseInputs */
/** @typedef {{}} VersionInputs */
/** @typedef {{}} View_ReleaseInputs */
/** @typedef {{}} View_Release_ActionInputs */
/** @typedef {{}} Waiting_For_UpdateInputs */
/** @typedef {{}} WeeklyInputs */
/** @typedef {{}} Welcome_HintInputs */
/** @typedef {{}} Welcome_To_Ai_UsageInputs */
/** @typedef {{}} What_Changed_Each_VersionInputs */
/** @typedef {{}} You_Have_No_Rate_Limit_ResetsInputs */
/** @typedef {{}} Youre_Up_To_DateInputs */
import * as __en from "./en.js"
import * as __pt_br2 from "./pt-BR.js"
import * as __ko from "./ko.js"
import * as __es from "./es.js"
/**
* | output |
* | --- |
* | "10 minutes" |
*
* @param {_10_MinutesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _10_minutes = /** @type {((inputs?: _10_MinutesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_10_MinutesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._10_minutes(inputs)
	if (locale === "ko") return __ko._10_minutes(inputs)
	if (locale === "es") return __es._10_minutes(inputs)
	return __en._10_minutes(inputs)
});
export { _10_minutes as "10_minutes" }
/**
* | output |
* | --- |
* | "12-hour" |
*
* @param {_12_HourInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _12_hour = /** @type {((inputs?: _12_HourInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_12_HourInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._12_hour(inputs)
	if (locale === "ko") return __ko._12_hour(inputs)
	if (locale === "es") return __es._12_hour(inputs)
	return __en._12_hour(inputs)
});
export { _12_hour as "12_hour" }
/**
* | output |
* | --- |
* | "15 minutes" |
*
* @param {_15_MinutesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _15_minutes = /** @type {((inputs?: _15_MinutesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_15_MinutesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._15_minutes(inputs)
	if (locale === "ko") return __ko._15_minutes(inputs)
	if (locale === "es") return __es._15_minutes(inputs)
	return __en._15_minutes(inputs)
});
export { _15_minutes as "15_minutes" }
/**
* | output |
* | --- |
* | "1 hour" |
*
* @param {_1_HourInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _1_hour = /** @type {((inputs?: _1_HourInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_1_HourInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._1_hour(inputs)
	if (locale === "ko") return __ko._1_hour(inputs)
	if (locale === "es") return __es._1_hour(inputs)
	return __en._1_hour(inputs)
});
export { _1_hour as "1_hour" }
/**
* | output |
* | --- |
* | "1 minute" |
*
* @param {_1_MinuteInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _1_minute = /** @type {((inputs?: _1_MinuteInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_1_MinuteInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._1_minute(inputs)
	if (locale === "ko") return __ko._1_minute(inputs)
	if (locale === "es") return __es._1_minute(inputs)
	return __en._1_minute(inputs)
});
export { _1_minute as "1_minute" }
/**
* | output |
* | --- |
* | "24-hour" |
*
* @param {_24_HourInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _24_hour = /** @type {((inputs?: _24_HourInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_24_HourInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._24_hour(inputs)
	if (locale === "ko") return __ko._24_hour(inputs)
	if (locale === "es") return __es._24_hour(inputs)
	return __en._24_hour(inputs)
});
export { _24_hour as "24_hour" }
/**
* | output |
* | --- |
* | "30 minutes" |
*
* @param {_30_MinutesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _30_minutes = /** @type {((inputs?: _30_MinutesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_30_MinutesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._30_minutes(inputs)
	if (locale === "ko") return __ko._30_minutes(inputs)
	if (locale === "es") return __es._30_minutes(inputs)
	return __en._30_minutes(inputs)
});
export { _30_minutes as "30_minutes" }
/**
* | output |
* | --- |
* | "5-hour" |
*
* @param {_5_HourInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _5_hour = /** @type {((inputs?: _5_HourInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_5_HourInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._5_hour(inputs)
	if (locale === "ko") return __ko._5_hour(inputs)
	if (locale === "es") return __es._5_hour(inputs)
	return __en._5_hour(inputs)
});
export { _5_hour as "5_hour" }
/**
* | output |
* | --- |
* | "5 minutes" |
*
* @param {_5_MinutesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
const _5_minutes = /** @type {((inputs?: _5_MinutesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<_5_MinutesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2._5_minutes(inputs)
	if (locale === "ko") return __ko._5_minutes(inputs)
	if (locale === "es") return __es._5_minutes(inputs)
	return __en._5_minutes(inputs)
});
export { _5_minutes as "5_minutes" }
/**
* | output |
* | --- |
* | "About" |
*
* @param {AboutInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const about = /** @type {((inputs?: AboutInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<AboutInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.about(inputs)
	if (locale === "ko") return __ko.about(inputs)
	if (locale === "es") return __es.about(inputs)
	return __en.about(inputs)
});
/**
* | output |
* | --- |
* | "How much of each AI plan you have left — Claude, Codex, Cursor, Copilot and many more — right in the menu bar, with reset times and pacing so a limit never c..." |
*
* @param {About_Summary_Menu_BarInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const about_summary_menu_bar = /** @type {((inputs?: About_Summary_Menu_BarInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<About_Summary_Menu_BarInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.about_summary_menu_bar(inputs)
	if (locale === "ko") return __ko.about_summary_menu_bar(inputs)
	if (locale === "es") return __es.about_summary_menu_bar(inputs)
	return __en.about_summary_menu_bar(inputs)
});
/**
* | output |
* | --- |
* | "How much of each AI plan you have left — Claude, Codex, Cursor, Copilot and many more — right in the system tray, with reset times and pacing so a limit neve..." |
*
* @param {About_Summary_TrayInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const about_summary_tray = /** @type {((inputs?: About_Summary_TrayInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<About_Summary_TrayInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.about_summary_tray(inputs)
	if (locale === "ko") return __ko.about_summary_tray(inputs)
	if (locale === "es") return __es.about_summary_tray(inputs)
	return __en.about_summary_tray(inputs)
});
/**
* | output |
* | --- |
* | "Accounts" |
*
* @param {AccountsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const accounts = /** @type {((inputs?: AccountsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<AccountsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.accounts(inputs)
	if (locale === "ko") return __ko.accounts(inputs)
	if (locale === "es") return __es.accounts(inputs)
	return __en.accounts(inputs)
});
/**
* | output |
* | --- |
* | "Activity" |
*
* @param {ActivityInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const activity = /** @type {((inputs?: ActivityInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ActivityInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.activity(inputs)
	if (locale === "ko") return __ko.activity(inputs)
	if (locale === "es") return __es.activity(inputs)
	return __en.activity(inputs)
});
/**
* | output |
* | --- |
* | "Add account" |
*
* @param {Add_AccountInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const add_account = /** @type {((inputs?: Add_AccountInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Add_AccountInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.add_account(inputs)
	if (locale === "ko") return __ko.add_account(inputs)
	if (locale === "es") return __es.add_account(inputs)
	return __en.add_account(inputs)
});
/**
* | output |
* | --- |
* | "Add Claude Code account" |
*
* @param {Add_Claude_Code_AccountInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const add_claude_code_account = /** @type {((inputs?: Add_Claude_Code_AccountInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Add_Claude_Code_AccountInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.add_claude_code_account(inputs)
	if (locale === "ko") return __ko.add_claude_code_account(inputs)
	if (locale === "es") return __es.add_claude_code_account(inputs)
	return __en.add_claude_code_account(inputs)
});
/**
* | output |
* | --- |
* | "Add Claude Desktop account" |
*
* @param {Add_Claude_Desktop_AccountInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const add_claude_desktop_account = /** @type {((inputs?: Add_Claude_Desktop_AccountInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Add_Claude_Desktop_AccountInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.add_claude_desktop_account(inputs)
	if (locale === "ko") return __ko.add_claude_desktop_account(inputs)
	if (locale === "es") return __es.add_claude_desktop_account(inputs)
	return __en.add_claude_desktop_account(inputs)
});
/**
* | output |
* | --- |
* | "Add Codex account" |
*
* @param {Add_Codex_AccountInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const add_codex_account = /** @type {((inputs?: Add_Codex_AccountInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Add_Codex_AccountInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.add_codex_account(inputs)
	if (locale === "ko") return __ko.add_codex_account(inputs)
	if (locale === "es") return __es.add_codex_account(inputs)
	return __en.add_codex_account(inputs)
});
/**
* | output |
* | --- |
* | "Add one to start tracking usage." |
*
* @param {Add_One_To_Track_UsageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const add_one_to_track_usage = /** @type {((inputs?: Add_One_To_Track_UsageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Add_One_To_Track_UsageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.add_one_to_track_usage(inputs)
	if (locale === "ko") return __ko.add_one_to_track_usage(inputs)
	if (locale === "es") return __es.add_one_to_track_usage(inputs)
	return __en.add_one_to_track_usage(inputs)
});
/**
* | output |
* | --- |
* | "Alert threshold" |
*
* @param {Alert_ThresholdInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const alert_threshold = /** @type {((inputs?: Alert_ThresholdInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Alert_ThresholdInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.alert_threshold(inputs)
	if (locale === "ko") return __ko.alert_threshold(inputs)
	if (locale === "es") return __es.alert_threshold(inputs)
	return __en.alert_threshold(inputs)
});
/**
* | output |
* | --- |
* | "Notify when a fresh usage reading reaches this percentage." |
*
* @param {Alert_Threshold_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const alert_threshold_hint = /** @type {((inputs?: Alert_Threshold_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Alert_Threshold_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.alert_threshold_hint(inputs)
	if (locale === "ko") return __ko.alert_threshold_hint(inputs)
	if (locale === "es") return __es.alert_threshold_hint(inputs)
	return __en.alert_threshold_hint(inputs)
});
/**
* | output |
* | --- |
* | "Alerts" |
*
* @param {AlertsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const alerts = /** @type {((inputs?: AlertsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<AlertsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.alerts(inputs)
	if (locale === "ko") return __ko.alerts(inputs)
	if (locale === "es") return __es.alerts(inputs)
	return __en.alerts(inputs)
});
/**
* | output |
* | --- |
* | "All providers" |
*
* @param {All_ProvidersInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const all_providers = /** @type {((inputs?: All_ProvidersInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<All_ProvidersInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.all_providers(inputs)
	if (locale === "ko") return __ko.all_providers(inputs)
	if (locale === "es") return __es.all_providers(inputs)
	return __en.all_providers(inputs)
});
/**
* | output |
* | --- |
* | "Turn a provider on to fetch it. Changes are saved to config.toml." |
*
* @param {All_Providers_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const all_providers_hint = /** @type {((inputs?: All_Providers_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<All_Providers_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.all_providers_hint(inputs)
	if (locale === "ko") return __ko.all_providers_hint(inputs)
	if (locale === "es") return __es.all_providers_hint(inputs)
	return __en.all_providers_hint(inputs)
});
/**
* | output |
* | --- |
* | "Always show" |
*
* @param {Always_ShowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const always_show = /** @type {((inputs?: Always_ShowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Always_ShowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.always_show(inputs)
	if (locale === "ko") return __ko.always_show(inputs)
	if (locale === "es") return __es.always_show(inputs)
	return __en.always_show(inputs)
});
/**
* | output |
* | --- |
* | "Always Show Pacing" |
*
* @param {Always_Show_PacingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const always_show_pacing = /** @type {((inputs?: Always_Show_PacingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Always_Show_PacingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.always_show_pacing(inputs)
	if (locale === "ko") return __ko.always_show_pacing(inputs)
	if (locale === "es") return __es.always_show_pacing(inputs)
	return __en.always_show_pacing(inputs)
});
/**
* | output |
* | --- |
* | "Show the pace note on every metric. Off, only rows near their limit show it." |
*
* @param {Always_Show_Pacing_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const always_show_pacing_hint = /** @type {((inputs?: Always_Show_Pacing_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Always_Show_Pacing_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.always_show_pacing_hint(inputs)
	if (locale === "ko") return __ko.always_show_pacing_hint(inputs)
	if (locale === "es") return __es.always_show_pacing_hint(inputs)
	return __en.always_show_pacing_hint(inputs)
});
/**
* | output |
* | --- |
* | "Always Visible" |
*
* @param {Always_VisibleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const always_visible = /** @type {((inputs?: Always_VisibleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Always_VisibleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.always_visible(inputs)
	if (locale === "ko") return __ko.always_visible(inputs)
	if (locale === "es") return __es.always_visible(inputs)
	return __en.always_visible(inputs)
});
/**
* | output |
* | --- |
* | "Antigravity isn't running" |
*
* @param {Antigravity_Not_RunningInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const antigravity_not_running = /** @type {((inputs?: Antigravity_Not_RunningInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Antigravity_Not_RunningInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.antigravity_not_running(inputs)
	if (locale === "ko") return __ko.antigravity_not_running(inputs)
	if (locale === "es") return __es.antigravity_not_running(inputs)
	return __en.antigravity_not_running(inputs)
});
/**
* | output |
* | --- |
* | "Open the Antigravity app or an agy session, then Refresh." |
*
* @param {Antigravity_Start_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const antigravity_start_hint = /** @type {((inputs?: Antigravity_Start_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Antigravity_Start_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.antigravity_start_hint(inputs)
	if (locale === "ko") return __ko.antigravity_start_hint(inputs)
	if (locale === "es") return __es.antigravity_start_hint(inputs)
	return __en.antigravity_start_hint(inputs)
});
/**
* | output |
* | --- |
* | "Checking the key with {provider}…" |
*
* @param {Api_Key_CheckingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_checking = /** @type {((inputs: Api_Key_CheckingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_CheckingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_checking(inputs)
	if (locale === "ko") return __ko.api_key_checking(inputs)
	if (locale === "es") return __es.api_key_checking(inputs)
	return __en.api_key_checking(inputs)
});
/**
* | output |
* | --- |
* | "Checking…" |
*
* @param {Api_Key_Checking_ShortInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_checking_short = /** @type {((inputs?: Api_Key_Checking_ShortInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_Checking_ShortInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_checking_short(inputs)
	if (locale === "ko") return __ko.api_key_checking_short(inputs)
	if (locale === "es") return __es.api_key_checking_short(inputs)
	return __en.api_key_checking_short(inputs)
});
/**
* | output |
* | --- |
* | "{provider} key" |
*
* @param {Api_Key_Dialog_TitleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_dialog_title = /** @type {((inputs: Api_Key_Dialog_TitleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_Dialog_TitleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_dialog_title(inputs)
	if (locale === "ko") return __ko.api_key_dialog_title(inputs)
	if (locale === "es") return __es.api_key_dialog_title(inputs)
	return __en.api_key_dialog_title(inputs)
});
/**
* | output |
* | --- |
* | "On macOS you can point at a login-Keychain item instead of pasting the key: type kc: followed by the item's name, e.g. kc:MyZaiKey. That is the -s name from ..." |
*
* @param {Api_Key_Keychain_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_keychain_hint = /** @type {((inputs?: Api_Key_Keychain_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_Keychain_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_keychain_hint(inputs)
	if (locale === "ko") return __ko.api_key_keychain_hint(inputs)
	if (locale === "es") return __es.api_key_keychain_hint(inputs)
	return __en.api_key_keychain_hint(inputs)
});
/**
* | output |
* | --- |
* | "No answer from {provider} yet. Try again in a moment." |
*
* @param {Api_Key_No_AnswerInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_no_answer = /** @type {((inputs: Api_Key_No_AnswerInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_No_AnswerInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_no_answer(inputs)
	if (locale === "ko") return __ko.api_key_no_answer(inputs)
	if (locale === "es") return __es.api_key_no_answer(inputs)
	return __en.api_key_no_answer(inputs)
});
/**
* | output |
* | --- |
* | "{provider} rejected this key." |
*
* @param {Api_Key_RejectedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_rejected = /** @type {((inputs: Api_Key_RejectedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_RejectedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_rejected(inputs)
	if (locale === "ko") return __ko.api_key_rejected(inputs)
	if (locale === "es") return __es.api_key_rejected(inputs)
	return __en.api_key_rejected(inputs)
});
/**
* | output |
* | --- |
* | "Save" |
*
* @param {Api_Key_SaveInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_save = /** @type {((inputs?: Api_Key_SaveInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_SaveInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_save(inputs)
	if (locale === "ko") return __ko.api_key_save(inputs)
	if (locale === "es") return __es.api_key_save(inputs)
	return __en.api_key_save(inputs)
});
/**
* | output |
* | --- |
* | "Saved in config.toml, readable only by you." |
*
* @param {Api_Key_Stored_NoteInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_key_stored_note = /** @type {((inputs?: Api_Key_Stored_NoteInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_Key_Stored_NoteInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_key_stored_note(inputs)
	if (locale === "ko") return __ko.api_key_stored_note(inputs)
	if (locale === "es") return __es.api_key_stored_note(inputs)
	return __en.api_key_stored_note(inputs)
});
/**
* | output |
* | --- |
* | "API Keys" |
*
* @param {Api_KeysInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const api_keys = /** @type {((inputs?: Api_KeysInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Api_KeysInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.api_keys(inputs)
	if (locale === "ko") return __ko.api_keys(inputs)
	if (locale === "es") return __es.api_keys(inputs)
	return __en.api_keys(inputs)
});
/**
* | output |
* | --- |
* | "App Icon" |
*
* @param {App_IconInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const app_icon = /** @type {((inputs?: App_IconInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<App_IconInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.app_icon(inputs)
	if (locale === "ko") return __ko.app_icon(inputs)
	if (locale === "es") return __es.app_icon(inputs)
	return __en.app_icon(inputs)
});
/**
* | output |
* | --- |
* | "Appearance" |
*
* @param {AppearanceInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const appearance = /** @type {((inputs?: AppearanceInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<AppearanceInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.appearance(inputs)
	if (locale === "ko") return __ko.appearance(inputs)
	if (locale === "es") return __es.appearance(inputs)
	return __en.appearance(inputs)
});
/**
* | output |
* | --- |
* | "Auto" |
*
* @param {AutoInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const auto = /** @type {((inputs?: AutoInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<AutoInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.auto(inputs)
	if (locale === "ko") return __ko.auto(inputs)
	if (locale === "es") return __es.auto(inputs)
	return __en.auto(inputs)
});
/**
* | output |
* | --- |
* | "Automatic" |
*
* @param {AutomaticInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const automatic = /** @type {((inputs?: AutomaticInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<AutomaticInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.automatic(inputs)
	if (locale === "ko") return __ko.automatic(inputs)
	if (locale === "es") return __es.automatic(inputs)
	return __en.automatic(inputs)
});
/**
* | output |
* | --- |
* | "available" |
*
* @param {AvailableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const available = /** @type {((inputs?: AvailableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<AvailableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.available(inputs)
	if (locale === "ko") return __ko.available(inputs)
	if (locale === "es") return __es.available(inputs)
	return __en.available(inputs)
});
/**
* | output |
* | --- |
* | "+{count} more" |
*
* @param {Available_MoreInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const available_more = /** @type {((inputs: Available_MoreInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Available_MoreInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.available_more(inputs)
	if (locale === "ko") return __ko.available_more(inputs)
	if (locale === "es") return __es.available_more(inputs)
	return __en.available_more(inputs)
});
/**
* | output |
* | --- |
* | "available reset" |
*
* @param {Available_ResetInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const available_reset = /** @type {((inputs?: Available_ResetInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Available_ResetInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.available_reset(inputs)
	if (locale === "ko") return __ko.available_reset(inputs)
	if (locale === "es") return __es.available_reset(inputs)
	return __en.available_reset(inputs)
});
/**
* | output |
* | --- |
* | "available resets" |
*
* @param {Available_ResetsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const available_resets = /** @type {((inputs?: Available_ResetsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Available_ResetsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.available_resets(inputs)
	if (locale === "ko") return __ko.available_resets(inputs)
	if (locale === "es") return __es.available_resets(inputs)
	return __en.available_resets(inputs)
});
/**
* | output |
* | --- |
* | "available" |
*
* @param {Available_SingularInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const available_singular = /** @type {((inputs?: Available_SingularInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Available_SingularInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.available_singular(inputs)
	if (locale === "ko") return __ko.available_singular(inputs)
	if (locale === "es") return __es.available_singular(inputs)
	return __en.available_singular(inputs)
});
/**
* | output |
* | --- |
* | "Back" |
*
* @param {BackInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const back = /** @type {((inputs?: BackInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<BackInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.back(inputs)
	if (locale === "ko") return __ko.back(inputs)
	if (locale === "es") return __es.back(inputs)
	return __en.back(inputs)
});
/**
* | output |
* | --- |
* | "Balance" |
*
* @param {BalanceInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const balance = /** @type {((inputs?: BalanceInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<BalanceInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.balance(inputs)
	if (locale === "ko") return __ko.balance(inputs)
	if (locale === "es") return __es.balance(inputs)
	return __en.balance(inputs)
});
/**
* | output |
* | --- |
* | "Bugs, provider requests, ideas" |
*
* @param {Bugs_Provider_Requests_IdeasInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const bugs_provider_requests_ideas = /** @type {((inputs?: Bugs_Provider_Requests_IdeasInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Bugs_Provider_Requests_IdeasInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.bugs_provider_requests_ideas(inputs)
	if (locale === "ko") return __ko.bugs_provider_requests_ideas(inputs)
	if (locale === "es") return __es.bugs_provider_requests_ideas(inputs)
	return __en.bugs_provider_requests_ideas(inputs)
});
/**
* | output |
* | --- |
* | "Cached" |
*
* @param {CachedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const cached = /** @type {((inputs?: CachedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<CachedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.cached(inputs)
	if (locale === "ko") return __ko.cached(inputs)
	if (locale === "es") return __es.cached(inputs)
	return __en.cached(inputs)
});
/**
* | output |
* | --- |
* | "Can't reach the server" |
*
* @param {Can_T_Reach_The_ServerInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const can_t_reach_the_server = /** @type {((inputs?: Can_T_Reach_The_ServerInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Can_T_Reach_The_ServerInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.can_t_reach_the_server(inputs)
	if (locale === "ko") return __ko.can_t_reach_the_server(inputs)
	if (locale === "es") return __es.can_t_reach_the_server(inputs)
	return __en.can_t_reach_the_server(inputs)
});
/**
* | output |
* | --- |
* | "Cancel" |
*
* @param {CancelInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const cancel = /** @type {((inputs?: CancelInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<CancelInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.cancel(inputs)
	if (locale === "ko") return __ko.cancel(inputs)
	if (locale === "es") return __es.cancel(inputs)
	return __en.cancel(inputs)
});
/**
* | output |
* | --- |
* | "Chart" |
*
* @param {ChartInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const chart = /** @type {((inputs?: ChartInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ChartInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.chart(inputs)
	if (locale === "ko") return __ko.chart(inputs)
	if (locale === "es") return __es.chart(inputs)
	return __en.chart(inputs)
});
/**
* | output |
* | --- |
* | "Check for Updates…" |
*
* @param {Check_For_UpdatesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const check_for_updates = /** @type {((inputs?: Check_For_UpdatesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Check_For_UpdatesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.check_for_updates(inputs)
	if (locale === "ko") return __ko.check_for_updates(inputs)
	if (locale === "es") return __es.check_for_updates(inputs)
	return __en.check_for_updates(inputs)
});
/**
* | output |
* | --- |
* | "Check for Updates" |
*
* @param {Check_For_Updates_SettingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const check_for_updates_setting = /** @type {((inputs?: Check_For_Updates_SettingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Check_For_Updates_SettingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.check_for_updates_setting(inputs)
	if (locale === "ko") return __ko.check_for_updates_setting(inputs)
	if (locale === "es") return __es.check_for_updates_setting(inputs)
	return __en.check_for_updates_setting(inputs)
});
/**
* | output |
* | --- |
* | "Check Now" |
*
* @param {Check_NowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const check_now = /** @type {((inputs?: Check_NowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Check_NowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.check_now(inputs)
	if (locale === "ko") return __ko.check_now(inputs)
	if (locale === "es") return __es.check_now(inputs)
	return __en.check_now(inputs)
});
/**
* | output |
* | --- |
* | "Check now" |
*
* @param {Check_Now_LowercaseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const check_now_lowercase = /** @type {((inputs?: Check_Now_LowercaseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Check_Now_LowercaseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.check_now_lowercase(inputs)
	if (locale === "ko") return __ko.check_now_lowercase(inputs)
	if (locale === "es") return __es.check_now_lowercase(inputs)
	return __en.check_now_lowercase(inputs)
});
/**
* | output |
* | --- |
* | "Checking…" |
*
* @param {CheckingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const checking = /** @type {((inputs?: CheckingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<CheckingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.checking(inputs)
	if (locale === "ko") return __ko.checking(inputs)
	if (locale === "es") return __es.checking(inputs)
	return __en.checking(inputs)
});
/**
* | output |
* | --- |
* | "Checking for Updates…" |
*
* @param {Checking_For_UpdatesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const checking_for_updates = /** @type {((inputs?: Checking_For_UpdatesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Checking_For_UpdatesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.checking_for_updates(inputs)
	if (locale === "ko") return __ko.checking_for_updates(inputs)
	if (locale === "es") return __es.checking_for_updates(inputs)
	return __en.checking_for_updates(inputs)
});
/**
* | output |
* | --- |
* | "Choose what's visible and where" |
*
* @param {Choose_What_S_Visible_And_WhereInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const choose_what_s_visible_and_where = /** @type {((inputs?: Choose_What_S_Visible_And_WhereInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Choose_What_S_Visible_And_WhereInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.choose_what_s_visible_and_where(inputs)
	if (locale === "ko") return __ko.choose_what_s_visible_and_where(inputs)
	if (locale === "es") return __es.choose_what_s_visible_and_where(inputs)
	return __en.choose_what_s_visible_and_where(inputs)
});
/**
* | output |
* | --- |
* | "Classic" |
*
* @param {ClassicInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const classic = /** @type {((inputs?: ClassicInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ClassicInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.classic(inputs)
	if (locale === "ko") return __ko.classic(inputs)
	if (locale === "es") return __es.classic(inputs)
	return __en.classic(inputs)
});
/**
* | output |
* | --- |
* | "Clear shortcut" |
*
* @param {Clear_ShortcutInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const clear_shortcut = /** @type {((inputs?: Clear_ShortcutInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Clear_ShortcutInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.clear_shortcut(inputs)
	if (locale === "ko") return __ko.clear_shortcut(inputs)
	if (locale === "es") return __es.clear_shortcut(inputs)
	return __en.clear_shortcut(inputs)
});
/**
* | output |
* | --- |
* | "Click again to confirm" |
*
* @param {Click_Again_To_ConfirmInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const click_again_to_confirm = /** @type {((inputs?: Click_Again_To_ConfirmInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Click_Again_To_ConfirmInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.click_again_to_confirm(inputs)
	if (locale === "ko") return __ko.click_again_to_confirm(inputs)
	if (locale === "es") return __es.click_again_to_confirm(inputs)
	return __en.click_again_to_confirm(inputs)
});
/**
* | output |
* | --- |
* | "Click to record a shortcut" |
*
* @param {Click_To_Record_A_ShortcutInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const click_to_record_a_shortcut = /** @type {((inputs?: Click_To_Record_A_ShortcutInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Click_To_Record_A_ShortcutInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.click_to_record_a_shortcut(inputs)
	if (locale === "ko") return __ko.click_to_record_a_shortcut(inputs)
	if (locale === "es") return __es.click_to_record_a_shortcut(inputs)
	return __en.click_to_record_a_shortcut(inputs)
});
/**
* | output |
* | --- |
* | "Close" |
*
* @param {CloseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const close = /** @type {((inputs?: CloseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<CloseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.close(inputs)
	if (locale === "ko") return __ko.close(inputs)
	if (locale === "es") return __es.close(inputs)
	return __en.close(inputs)
});
/**
* | output |
* | --- |
* | "Check your connection, then Refresh." |
*
* @param {Connection_Retry_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const connection_retry_hint = /** @type {((inputs?: Connection_Retry_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Connection_Retry_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.connection_retry_hint(inputs)
	if (locale === "ko") return __ko.connection_retry_hint(inputs)
	if (locale === "es") return __es.connection_retry_hint(inputs)
	return __en.connection_retry_hint(inputs)
});
/**
* | output |
* | --- |
* | "Copied to clipboard" |
*
* @param {Copied_To_ClipboardInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const copied_to_clipboard = /** @type {((inputs?: Copied_To_ClipboardInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Copied_To_ClipboardInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.copied_to_clipboard(inputs)
	if (locale === "ko") return __ko.copied_to_clipboard(inputs)
	if (locale === "es") return __es.copied_to_clipboard(inputs)
	return __en.copied_to_clipboard(inputs)
});
/**
* | output |
* | --- |
* | "Copy as image" |
*
* @param {Copy_As_ImageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const copy_as_image = /** @type {((inputs?: Copy_As_ImageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Copy_As_ImageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.copy_as_image(inputs)
	if (locale === "ko") return __ko.copy_as_image(inputs)
	if (locale === "es") return __es.copy_as_image(inputs)
	return __en.copy_as_image(inputs)
});
/**
* | output |
* | --- |
* | "Could not copy the image" |
*
* @param {Copy_Image_FailedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const copy_image_failed = /** @type {((inputs?: Copy_Image_FailedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Copy_Image_FailedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.copy_image_failed(inputs)
	if (locale === "ko") return __ko.copy_image_failed(inputs)
	if (locale === "es") return __es.copy_image_failed(inputs)
	return __en.copy_image_failed(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't load usage" |
*
* @param {Couldn_T_Load_UsageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const couldn_t_load_usage = /** @type {((inputs?: Couldn_T_Load_UsageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Couldn_T_Load_UsageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.couldn_t_load_usage(inputs)
	if (locale === "ko") return __ko.couldn_t_load_usage(inputs)
	if (locale === "es") return __es.couldn_t_load_usage(inputs)
	return __en.couldn_t_load_usage(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't read local files" |
*
* @param {Couldn_T_Read_Local_FilesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const couldn_t_read_local_files = /** @type {((inputs?: Couldn_T_Read_Local_FilesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Couldn_T_Read_Local_FilesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.couldn_t_read_local_files(inputs)
	if (locale === "ko") return __ko.couldn_t_read_local_files(inputs)
	if (locale === "es") return __es.couldn_t_read_local_files(inputs)
	return __en.couldn_t_read_local_files(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't read usage data" |
*
* @param {Couldn_T_Read_Usage_DataInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const couldn_t_read_usage_data = /** @type {((inputs?: Couldn_T_Read_Usage_DataInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Couldn_T_Read_Usage_DataInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.couldn_t_read_usage_data(inputs)
	if (locale === "ko") return __ko.couldn_t_read_usage_data(inputs)
	if (locale === "es") return __es.couldn_t_read_usage_data(inputs)
	return __en.couldn_t_read_usage_data(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't update" |
*
* @param {Couldn_T_UpdateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const couldn_t_update = /** @type {((inputs?: Couldn_T_UpdateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Couldn_T_UpdateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.couldn_t_update(inputs)
	if (locale === "ko") return __ko.couldn_t_update(inputs)
	if (locale === "es") return __es.couldn_t_update(inputs)
	return __en.couldn_t_update(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't check" |
*
* @param {Couldnt_CheckInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const couldnt_check = /** @type {((inputs?: Couldnt_CheckInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Couldnt_CheckInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.couldnt_check(inputs)
	if (locale === "ko") return __ko.couldnt_check(inputs)
	if (locale === "es") return __es.couldnt_check(inputs)
	return __en.couldnt_check(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't Check for Updates" |
*
* @param {Couldnt_Check_For_Updates_TitleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const couldnt_check_for_updates_title = /** @type {((inputs?: Couldnt_Check_For_Updates_TitleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Couldnt_Check_For_Updates_TitleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.couldnt_check_for_updates_title(inputs)
	if (locale === "ko") return __ko.couldnt_check_for_updates_title(inputs)
	if (locale === "es") return __es.couldnt_check_for_updates_title(inputs)
	return __en.couldnt_check_for_updates_title(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't Update" |
*
* @param {Couldnt_Update_TitleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const couldnt_update_title = /** @type {((inputs?: Couldnt_Update_TitleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Couldnt_Update_TitleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.couldnt_update_title(inputs)
	if (locale === "ko") return __ko.couldnt_update_title(inputs)
	if (locale === "es") return __es.couldnt_update_title(inputs)
	return __en.couldnt_update_title(inputs)
});
/**
* | output |
* | --- |
* | "Countdown" |
*
* @param {CountdownInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const countdown = /** @type {((inputs?: CountdownInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<CountdownInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.countdown(inputs)
	if (locale === "ko") return __ko.countdown(inputs)
	if (locale === "es") return __es.countdown(inputs)
	return __en.countdown(inputs)
});
/**
* | output |
* | --- |
* | "Credit balance" |
*
* @param {Credit_BalanceInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const credit_balance = /** @type {((inputs?: Credit_BalanceInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Credit_BalanceInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.credit_balance(inputs)
	if (locale === "ko") return __ko.credit_balance(inputs)
	if (locale === "es") return __es.credit_balance(inputs)
	return __en.credit_balance(inputs)
});
/**
* | output |
* | --- |
* | "Credits" |
*
* @param {CreditsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const credits = /** @type {((inputs?: CreditsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<CreditsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.credits(inputs)
	if (locale === "ko") return __ko.credits(inputs)
	if (locale === "es") return __es.credits(inputs)
	return __en.credits(inputs)
});
/**
* | output |
* | --- |
* | "Current usage" |
*
* @param {Current_UsageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const current_usage = /** @type {((inputs?: Current_UsageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Current_UsageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.current_usage(inputs)
	if (locale === "ko") return __ko.current_usage(inputs)
	if (locale === "es") return __es.current_usage(inputs)
	return __en.current_usage(inputs)
});
/**
* | output |
* | --- |
* | "Customize" |
*
* @param {CustomizeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const customize = /** @type {((inputs?: CustomizeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<CustomizeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.customize(inputs)
	if (locale === "ko") return __ko.customize(inputs)
	if (locale === "es") return __es.customize(inputs)
	return __en.customize(inputs)
});
/**
* | output |
* | --- |
* | "Turn on Customize to choose what to show." |
*
* @param {Customize_Prompt_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const customize_prompt_hint = /** @type {((inputs?: Customize_Prompt_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Customize_Prompt_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.customize_prompt_hint(inputs)
	if (locale === "ko") return __ko.customize_prompt_hint(inputs)
	if (locale === "es") return __es.customize_prompt_hint(inputs)
	return __en.customize_prompt_hint(inputs)
});
/**
* | output |
* | --- |
* | "Customize Providers" |
*
* @param {Customize_ProvidersInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const customize_providers = /** @type {((inputs?: Customize_ProvidersInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Customize_ProvidersInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.customize_providers(inputs)
	if (locale === "ko") return __ko.customize_providers(inputs)
	if (locale === "es") return __es.customize_providers(inputs)
	return __en.customize_providers(inputs)
});
/**
* | output |
* | --- |
* | "Dark" |
*
* @param {DarkInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const dark = /** @type {((inputs?: DarkInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<DarkInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.dark(inputs)
	if (locale === "ko") return __ko.dark(inputs)
	if (locale === "es") return __es.dark(inputs)
	return __en.dark(inputs)
});
/**
* | output |
* | --- |
* | "Dashboard" |
*
* @param {DashboardInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const dashboard = /** @type {((inputs?: DashboardInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<DashboardInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.dashboard(inputs)
	if (locale === "ko") return __ko.dashboard(inputs)
	if (locale === "es") return __es.dashboard(inputs)
	return __en.dashboard(inputs)
});
/**
* | output |
* | --- |
* | "Date unavailable" |
*
* @param {Date_UnavailableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const date_unavailable = /** @type {((inputs?: Date_UnavailableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Date_UnavailableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.date_unavailable(inputs)
	if (locale === "ko") return __ko.date_unavailable(inputs)
	if (locale === "es") return __es.date_unavailable(inputs)
	return __en.date_unavailable(inputs)
});
/**
* | output |
* | --- |
* | "{day} at {time}" |
*
* @param {Day_AtInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const day_at = /** @type {((inputs: Day_AtInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Day_AtInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.day_at(inputs)
	if (locale === "ko") return __ko.day_at(inputs)
	if (locale === "es") return __es.day_at(inputs)
	return __en.day_at(inputs)
});
/**
* | output |
* | --- |
* | "{days}d ago" |
*
* @param {Days_AgoInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const days_ago = /** @type {((inputs: Days_AgoInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Days_AgoInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.days_ago(inputs)
	if (locale === "ko") return __ko.days_ago(inputs)
	if (locale === "es") return __es.days_ago(inputs)
	return __en.days_ago(inputs)
});
/**
* | output |
* | --- |
* | "Decrease width" |
*
* @param {Decrease_Popover_WidthInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const decrease_popover_width = /** @type {((inputs?: Decrease_Popover_WidthInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Decrease_Popover_WidthInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.decrease_popover_width(inputs)
	if (locale === "ko") return __ko.decrease_popover_width(inputs)
	if (locale === "es") return __es.decrease_popover_width(inputs)
	return __en.decrease_popover_width(inputs)
});
/**
* | output |
* | --- |
* | "Default" |
*
* @param {Default_AccountInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const default_account = /** @type {((inputs?: Default_AccountInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Default_AccountInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.default_account(inputs)
	if (locale === "ko") return __ko.default_account(inputs)
	if (locale === "es") return __es.default_account(inputs)
	return __en.default_account(inputs)
});
/**
* | output |
* | --- |
* | "Detect Providers" |
*
* @param {Detect_ProvidersInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const detect_providers = /** @type {((inputs?: Detect_ProvidersInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Detect_ProvidersInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.detect_providers(inputs)
	if (locale === "ko") return __ko.detect_providers(inputs)
	if (locale === "es") return __es.detect_providers(inputs)
	return __en.detect_providers(inputs)
});
/**
* | output |
* | --- |
* | "Development build" |
*
* @param {Development_BuildInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const development_build = /** @type {((inputs?: Development_BuildInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Development_BuildInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.development_build(inputs)
	if (locale === "ko") return __ko.development_build(inputs)
	if (locale === "es") return __es.development_build(inputs)
	return __en.development_build(inputs)
});
/**
* | output |
* | --- |
* | "Dismiss" |
*
* @param {DismissInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const dismiss = /** @type {((inputs?: DismissInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<DismissInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.dismiss(inputs)
	if (locale === "ko") return __ko.dismiss(inputs)
	if (locale === "es") return __es.dismiss(inputs)
	return __en.dismiss(inputs)
});
/**
* | output |
* | --- |
* | "Downloading…" |
*
* @param {DownloadingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const downloading = /** @type {((inputs?: DownloadingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<DownloadingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.downloading(inputs)
	if (locale === "ko") return __ko.downloading(inputs)
	if (locale === "es") return __es.downloading(inputs)
	return __en.downloading(inputs)
});
/**
* | output |
* | --- |
* | "Downloading the new version…" |
*
* @param {Downloading_New_VersionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const downloading_new_version = /** @type {((inputs?: Downloading_New_VersionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Downloading_New_VersionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.downloading_new_version(inputs)
	if (locale === "ko") return __ko.downloading_new_version(inputs)
	if (locale === "es") return __es.downloading_new_version(inputs)
	return __en.downloading_new_version(inputs)
});
/**
* | output |
* | --- |
* | "Downloading {version}…" |
*
* @param {Downloading_UpdateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const downloading_update = /** @type {((inputs: Downloading_UpdateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Downloading_UpdateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.downloading_update(inputs)
	if (locale === "ko") return __ko.downloading_update(inputs)
	if (locale === "es") return __es.downloading_update(inputs)
	return __en.downloading_update(inputs)
});
/**
* | output |
* | --- |
* | "Drag metrics here" |
*
* @param {Drag_Metrics_HereInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const drag_metrics_here = /** @type {((inputs?: Drag_Metrics_HereInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Drag_Metrics_HereInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.drag_metrics_here(inputs)
	if (locale === "ko") return __ko.drag_metrics_here(inputs)
	if (locale === "es") return __es.drag_metrics_here(inputs)
	return __en.drag_metrics_here(inputs)
});
/**
* | output |
* | --- |
* | "Try Refresh. If it keeps happening, Open TUI." |
*
* @param {Error_Recovery_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const error_recovery_hint = /** @type {((inputs?: Error_Recovery_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Error_Recovery_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.error_recovery_hint(inputs)
	if (locale === "ko") return __ko.error_recovery_hint(inputs)
	if (locale === "es") return __es.error_recovery_hint(inputs)
	return __en.error_recovery_hint(inputs)
});
/**
* | output |
* | --- |
* | "Estimated goal now" |
*
* @param {Estimated_Goal_NowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const estimated_goal_now = /** @type {((inputs?: Estimated_Goal_NowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Estimated_Goal_NowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.estimated_goal_now(inputs)
	if (locale === "ko") return __ko.estimated_goal_now(inputs)
	if (locale === "es") return __es.estimated_goal_now(inputs)
	return __en.estimated_goal_now(inputs)
});
/**
* | output |
* | --- |
* | "Estimating…" |
*
* @param {EstimatingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const estimating = /** @type {((inputs?: EstimatingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<EstimatingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.estimating(inputs)
	if (locale === "ko") return __ko.estimating(inputs)
	if (locale === "es") return __es.estimating(inputs)
	return __en.estimating(inputs)
});
/**
* | output |
* | --- |
* | "Exact time" |
*
* @param {Exact_TimeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const exact_time = /** @type {((inputs?: Exact_TimeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Exact_TimeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.exact_time(inputs)
	if (locale === "ko") return __ko.exact_time(inputs)
	if (locale === "es") return __es.exact_time(inputs)
	return __en.exact_time(inputs)
});
/**
* | output |
* | --- |
* | "expired" |
*
* @param {ExpiredInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const expired = /** @type {((inputs?: ExpiredInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ExpiredInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.expired(inputs)
	if (locale === "ko") return __ko.expired(inputs)
	if (locale === "es") return __es.expired(inputs)
	return __en.expired(inputs)
});
/**
* | output |
* | --- |
* | "Extra Usage" |
*
* @param {Extra_UsageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const extra_usage = /** @type {((inputs?: Extra_UsageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Extra_UsageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.extra_usage(inputs)
	if (locale === "ko") return __ko.extra_usage(inputs)
	if (locale === "es") return __es.extra_usage(inputs)
	return __en.extra_usage(inputs)
});
/**
* | output |
* | --- |
* | "for menu bar" |
*
* @param {For_Menu_BarInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const for_menu_bar = /** @type {((inputs?: For_Menu_BarInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<For_Menu_BarInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.for_menu_bar(inputs)
	if (locale === "ko") return __ko.for_menu_bar(inputs)
	if (locale === "es") return __es.for_menu_bar(inputs)
	return __en.for_menu_bar(inputs)
});
/**
* | output |
* | --- |
* | "General" |
*
* @param {GeneralInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const general = /** @type {((inputs?: GeneralInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<GeneralInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.general(inputs)
	if (locale === "ko") return __ko.general(inputs)
	if (locale === "es") return __es.general(inputs)
	return __en.general(inputs)
});
/**
* | output |
* | --- |
* | "Global Shortcut" |
*
* @param {Global_ShortcutInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const global_shortcut = /** @type {((inputs?: Global_ShortcutInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Global_ShortcutInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.global_shortcut(inputs)
	if (locale === "ko") return __ko.global_shortcut(inputs)
	if (locale === "es") return __es.global_shortcut(inputs)
	return __en.global_shortcut(inputs)
});
/**
* | output |
* | --- |
* | "Show or hide this popover from any app." |
*
* @param {Global_Shortcut_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const global_shortcut_hint = /** @type {((inputs?: Global_Shortcut_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Global_Shortcut_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.global_shortcut_hint(inputs)
	if (locale === "ko") return __ko.global_shortcut_hint(inputs)
	if (locale === "es") return __es.global_shortcut_hint(inputs)
	return __en.global_shortcut_hint(inputs)
});
/**
* | output |
* | --- |
* | "Goal now" |
*
* @param {Goal_NowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const goal_now = /** @type {((inputs?: Goal_NowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Goal_NowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.goal_now(inputs)
	if (locale === "ko") return __ko.goal_now(inputs)
	if (locale === "es") return __es.goal_now(inputs)
	return __en.goal_now(inputs)
});
/**
* | output |
* | --- |
* | "Hide key" |
*
* @param {Hide_KeyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const hide_key = /** @type {((inputs?: Hide_KeyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Hide_KeyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.hide_key(inputs)
	if (locale === "ko") return __ko.hide_key(inputs)
	if (locale === "es") return __es.hide_key(inputs)
	return __en.hide_key(inputs)
});
/**
* | output |
* | --- |
* | "Hide row" |
*
* @param {Hide_RowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const hide_row = /** @type {((inputs?: Hide_RowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Hide_RowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.hide_row(inputs)
	if (locale === "ko") return __ko.hide_row(inputs)
	if (locale === "es") return __es.hide_row(inputs)
	return __en.hide_row(inputs)
});
/**
* | output |
* | --- |
* | "Highest" |
*
* @param {HighestInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const highest = /** @type {((inputs?: HighestInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<HighestInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.highest(inputs)
	if (locale === "ko") return __ko.highest(inputs)
	if (locale === "es") return __es.highest(inputs)
	return __en.highest(inputs)
});
/**
* | output |
* | --- |
* | "{hours}h ago" |
*
* @param {Hours_AgoInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const hours_ago = /** @type {((inputs: Hours_AgoInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Hours_AgoInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.hours_ago(inputs)
	if (locale === "ko") return __ko.hours_ago(inputs)
	if (locale === "es") return __es.hours_ago(inputs)
	return __en.hours_ago(inputs)
});
/**
* | output |
* | --- |
* | "Active incident: {title}" |
*
* @param {Incident_ActiveInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const incident_active = /** @type {((inputs: Incident_ActiveInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Incident_ActiveInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.incident_active(inputs)
	if (locale === "ko") return __ko.incident_active(inputs)
	if (locale === "es") return __es.incident_active(inputs)
	return __en.incident_active(inputs)
});
/**
* | output |
* | --- |
* | "Increase width" |
*
* @param {Increase_Popover_WidthInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const increase_popover_width = /** @type {((inputs?: Increase_Popover_WidthInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Increase_Popover_WidthInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.increase_popover_width(inputs)
	if (locale === "ko") return __ko.increase_popover_width(inputs)
	if (locale === "es") return __es.increase_popover_width(inputs)
	return __en.increase_popover_width(inputs)
});
/**
* | output |
* | --- |
* | "Install" |
*
* @param {InstallInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const install = /** @type {((inputs?: InstallInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<InstallInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.install(inputs)
	if (locale === "ko") return __ko.install(inputs)
	if (locale === "es") return __es.install(inputs)
	return __en.install(inputs)
});
/**
* | output |
* | --- |
* | "Install Update" |
*
* @param {Install_UpdateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const install_update = /** @type {((inputs?: Install_UpdateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Install_UpdateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.install_update(inputs)
	if (locale === "ko") return __ko.install_update(inputs)
	if (locale === "es") return __es.install_update(inputs)
	return __en.install_update(inputs)
});
/**
* | output |
* | --- |
* | "Installing…" |
*
* @param {InstallingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const installing = /** @type {((inputs?: InstallingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<InstallingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.installing(inputs)
	if (locale === "ko") return __ko.installing(inputs)
	if (locale === "es") return __es.installing(inputs)
	return __en.installing(inputs)
});
/**
* | output |
* | --- |
* | "Installing the new version. AI Usage restarts by itself." |
*
* @param {Installing_New_VersionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const installing_new_version = /** @type {((inputs?: Installing_New_VersionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Installing_New_VersionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.installing_new_version(inputs)
	if (locale === "ko") return __ko.installing_new_version(inputs)
	if (locale === "es") return __es.installing_new_version(inputs)
	return __en.installing_new_version(inputs)
});
/**
* | output |
* | --- |
* | "Installing {version}. AI Usage restarts by itself." |
*
* @param {Installing_VersionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const installing_version = /** @type {((inputs: Installing_VersionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Installing_VersionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.installing_version(inputs)
	if (locale === "ko") return __ko.installing_version(inputs)
	if (locale === "es") return __es.installing_version(inputs)
	return __en.installing_version(inputs)
});
/**
* | output |
* | --- |
* | "just now" |
*
* @param {Just_NowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const just_now = /** @type {((inputs?: Just_NowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Just_NowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.just_now(inputs)
	if (locale === "ko") return __ko.just_now(inputs)
	if (locale === "es") return __es.just_now(inputs)
	return __en.just_now(inputs)
});
/**
* | output |
* | --- |
* | "Language" |
*
* @param {LanguageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const language = /** @type {((inputs?: LanguageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<LanguageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.language(inputs)
	if (locale === "ko") return __ko.language(inputs)
	if (locale === "es") return __es.language(inputs)
	return __en.language(inputs)
});
/**
* | output |
* | --- |
* | "Later" |
*
* @param {LaterInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const later = /** @type {((inputs?: LaterInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<LaterInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.later(inputs)
	if (locale === "ko") return __ko.later(inputs)
	if (locale === "es") return __es.later(inputs)
	return __en.later(inputs)
});
/**
* | output |
* | --- |
* | "{version} is the latest version." |
*
* @param {Latest_VersionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const latest_version = /** @type {((inputs: Latest_VersionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Latest_VersionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.latest_version(inputs)
	if (locale === "ko") return __ko.latest_version(inputs)
	if (locale === "es") return __es.latest_version(inputs)
	return __en.latest_version(inputs)
});
/**
* | output |
* | --- |
* | "Launch at Login" |
*
* @param {Launch_At_LoginInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const launch_at_login = /** @type {((inputs?: Launch_At_LoginInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Launch_At_LoginInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.launch_at_login(inputs)
	if (locale === "ko") return __ko.launch_at_login(inputs)
	if (locale === "es") return __es.launch_at_login(inputs)
	return __en.launch_at_login(inputs)
});
/**
* | output |
* | --- |
* | "Default (Bars)" |
*
* @param {Layout_BarsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_bars = /** @type {((inputs?: Layout_BarsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_BarsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_bars(inputs)
	if (locale === "ko") return __ko.layout_bars(inputs)
	if (locale === "es") return __es.layout_bars(inputs)
	return __en.layout_bars(inputs)
});
/**
* | output |
* | --- |
* | "Bars, separate accounts" |
*
* @param {Layout_Bars_SeparateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_bars_separate = /** @type {((inputs?: Layout_Bars_SeparateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_Bars_SeparateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_bars_separate(inputs)
	if (locale === "ko") return __ko.layout_bars_separate(inputs)
	if (locale === "es") return __es.layout_bars_separate(inputs)
	return __en.layout_bars_separate(inputs)
});
/**
* | output |
* | --- |
* | "Condensed gauges" |
*
* @param {Layout_Gauges_CondensedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_gauges_condensed = /** @type {((inputs?: Layout_Gauges_CondensedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_Gauges_CondensedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_gauges_condensed(inputs)
	if (locale === "ko") return __ko.layout_gauges_condensed(inputs)
	if (locale === "es") return __es.layout_gauges_condensed(inputs)
	return __en.layout_gauges_condensed(inputs)
});
/**
* | output |
* | --- |
* | "Layout menu" |
*
* @param {Layout_MenuInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_menu = /** @type {((inputs?: Layout_MenuInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_MenuInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_menu(inputs)
	if (locale === "ko") return __ko.layout_menu(inputs)
	if (locale === "es") return __es.layout_menu(inputs)
	return __en.layout_menu(inputs)
});
/**
* | output |
* | --- |
* | "Show a Layout picker in the footer to try alternative card views without changing the default." |
*
* @param {Layout_Menu_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_menu_hint = /** @type {((inputs?: Layout_Menu_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_Menu_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_menu_hint(inputs)
	if (locale === "ko") return __ko.layout_menu_hint(inputs)
	if (locale === "es") return __es.layout_menu_hint(inputs)
	return __en.layout_menu_hint(inputs)
});
/**
* | output |
* | --- |
* | "Condensed numbers, separate accounts" |
*
* @param {Layout_Numbers_Condensed_SeparateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_numbers_condensed_separate = /** @type {((inputs?: Layout_Numbers_Condensed_SeparateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_Numbers_Condensed_SeparateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_numbers_condensed_separate(inputs)
	if (locale === "ko") return __ko.layout_numbers_condensed_separate(inputs)
	if (locale === "es") return __es.layout_numbers_condensed_separate(inputs)
	return __en.layout_numbers_condensed_separate(inputs)
});
/**
* | output |
* | --- |
* | "Numbers on one line" |
*
* @param {Layout_Numbers_One_LineInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_numbers_one_line = /** @type {((inputs?: Layout_Numbers_One_LineInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_Numbers_One_LineInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_numbers_one_line(inputs)
	if (locale === "ko") return __ko.layout_numbers_one_line(inputs)
	if (locale === "es") return __es.layout_numbers_one_line(inputs)
	return __en.layout_numbers_one_line(inputs)
});
/**
* | output |
* | --- |
* | "Layout: {name}" |
*
* @param {Layout_PresetInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const layout_preset = /** @type {((inputs: Layout_PresetInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Layout_PresetInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.layout_preset(inputs)
	if (locale === "ko") return __ko.layout_preset(inputs)
	if (locale === "es") return __es.layout_preset(inputs)
	return __en.layout_preset(inputs)
});
/**
* | output |
* | --- |
* | "Left" |
*
* @param {LeftInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const left = /** @type {((inputs?: LeftInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<LeftInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.left(inputs)
	if (locale === "ko") return __ko.left(inputs)
	if (locale === "es") return __es.left(inputs)
	return __en.left(inputs)
});
/**
* | output |
* | --- |
* | "License" |
*
* @param {LicenseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const license = /** @type {((inputs?: LicenseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<LicenseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.license(inputs)
	if (locale === "ko") return __ko.license(inputs)
	if (locale === "es") return __es.license(inputs)
	return __en.license(inputs)
});
/**
* | output |
* | --- |
* | "Light" |
*
* @param {LightInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const light = /** @type {((inputs?: LightInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<LightInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.light(inputs)
	if (locale === "ko") return __ko.light(inputs)
	if (locale === "es") return __es.light(inputs)
	return __en.light(inputs)
});
/**
* | output |
* | --- |
* | "Limit {exact}" |
*
* @param {Limit_AtInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const limit_at = /** @type {((inputs: Limit_AtInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Limit_AtInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.limit_at(inputs)
	if (locale === "ko") return __ko.limit_at(inputs)
	if (locale === "es") return __es.limit_at(inputs)
	return __en.limit_at(inputs)
});
/**
* | output |
* | --- |
* | "Limit in {duration}" |
*
* @param {Limit_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const limit_in = /** @type {((inputs: Limit_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Limit_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.limit_in(inputs)
	if (locale === "ko") return __ko.limit_in(inputs)
	if (locale === "es") return __es.limit_in(inputs)
	return __en.limit_in(inputs)
});
/**
* | output |
* | --- |
* | "Limit reached" |
*
* @param {Limit_ReachedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const limit_reached = /** @type {((inputs?: Limit_ReachedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Limit_ReachedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.limit_reached(inputs)
	if (locale === "ko") return __ko.limit_reached(inputs)
	if (locale === "es") return __es.limit_reached(inputs)
	return __en.limit_reached(inputs)
});
/**
* | output |
* | --- |
* | "Logos" |
*
* @param {LogosInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const logos = /** @type {((inputs?: LogosInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<LogosInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.logos(inputs)
	if (locale === "ko") return __ko.logos(inputs)
	if (locale === "es") return __es.logos(inputs)
	return __en.logos(inputs)
});
/**
* | output |
* | --- |
* | "Looking for a newer release…" |
*
* @param {Looking_For_Newer_ReleaseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const looking_for_newer_release = /** @type {((inputs?: Looking_For_Newer_ReleaseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Looking_For_Newer_ReleaseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.looking_for_newer_release(inputs)
	if (locale === "ko") return __ko.looking_for_newer_release(inputs)
	if (locale === "es") return __es.looking_for_newer_release(inputs)
	return __en.looking_for_newer_release(inputs)
});
/**
* | output |
* | --- |
* | "MCP tools" |
*
* @param {Mcp_ToolsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const mcp_tools = /** @type {((inputs?: Mcp_ToolsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Mcp_ToolsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.mcp_tools(inputs)
	if (locale === "ko") return __ko.mcp_tools(inputs)
	if (locale === "es") return __es.mcp_tools(inputs)
	return __en.mcp_tools(inputs)
});
/**
* | output |
* | --- |
* | "Menu" |
*
* @param {MenuInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const menu = /** @type {((inputs?: MenuInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<MenuInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.menu(inputs)
	if (locale === "ko") return __ko.menu(inputs)
	if (locale === "es") return __es.menu(inputs)
	return __en.menu(inputs)
});
/**
* | output |
* | --- |
* | "Menu Bar" |
*
* @param {Menu_BarInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const menu_bar = /** @type {((inputs?: Menu_BarInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Menu_BarInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.menu_bar(inputs)
	if (locale === "ko") return __ko.menu_bar(inputs)
	if (locale === "es") return __es.menu_bar(inputs)
	return __en.menu_bar(inputs)
});
/**
* | output |
* | --- |
* | "Show Short Name" |
*
* @param {Menu_Bar_Short_NameInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const menu_bar_short_name = /** @type {((inputs?: Menu_Bar_Short_NameInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Menu_Bar_Short_NameInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.menu_bar_short_name(inputs)
	if (locale === "ko") return __ko.menu_bar_short_name(inputs)
	if (locale === "es") return __es.menu_bar_short_name(inputs)
	return __en.menu_bar_short_name(inputs)
});
/**
* | output |
* | --- |
* | "Beside the logo in the Quattro look. A provider without a logo always shows its name." |
*
* @param {Menu_Bar_Short_Name_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const menu_bar_short_name_hint = /** @type {((inputs?: Menu_Bar_Short_Name_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Menu_Bar_Short_Name_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.menu_bar_short_name_hint(inputs)
	if (locale === "ko") return __ko.menu_bar_short_name_hint(inputs)
	if (locale === "es") return __es.menu_bar_short_name_hint(inputs)
	return __en.menu_bar_short_name_hint(inputs)
});
/**
* | output |
* | --- |
* | "Menu Bar Shows" |
*
* @param {Menu_Bar_ShowsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const menu_bar_shows = /** @type {((inputs?: Menu_Bar_ShowsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Menu_Bar_ShowsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.menu_bar_shows(inputs)
	if (locale === "ko") return __ko.menu_bar_shows(inputs)
	if (locale === "es") return __es.menu_bar_shows(inputs)
	return __en.menu_bar_shows(inputs)
});
/**
* | output |
* | --- |
* | "App Icon shows the app's gauge. Chart and Logos show every provider's starred metrics. Quattro shows the selected provider's highest usage." |
*
* @param {Menu_Bar_Shows_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const menu_bar_shows_hint = /** @type {((inputs?: Menu_Bar_Shows_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Menu_Bar_Shows_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.menu_bar_shows_hint(inputs)
	if (locale === "ko") return __ko.menu_bar_shows_hint(inputs)
	if (locale === "es") return __es.menu_bar_shows_hint(inputs)
	return __en.menu_bar_shows_hint(inputs)
});
/**
* | output |
* | --- |
* | "metrics" |
*
* @param {Metric_PluralInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const metric_plural = /** @type {((inputs?: Metric_PluralInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Metric_PluralInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.metric_plural(inputs)
	if (locale === "ko") return __ko.metric_plural(inputs)
	if (locale === "es") return __es.metric_plural(inputs)
	return __en.metric_plural(inputs)
});
/**
* | output |
* | --- |
* | "metric" |
*
* @param {Metric_SingularInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const metric_singular = /** @type {((inputs?: Metric_SingularInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Metric_SingularInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.metric_singular(inputs)
	if (locale === "ko") return __ko.metric_singular(inputs)
	if (locale === "es") return __es.metric_singular(inputs)
	return __en.metric_singular(inputs)
});
/**
* | output |
* | --- |
* | "{minutes}m ago" |
*
* @param {Minutes_AgoInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const minutes_ago = /** @type {((inputs: Minutes_AgoInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Minutes_AgoInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.minutes_ago(inputs)
	if (locale === "ko") return __ko.minutes_ago(inputs)
	if (locale === "es") return __es.minutes_ago(inputs)
	return __en.minutes_ago(inputs)
});
/**
* | output |
* | --- |
* | "MIT — free to use, change and share" |
*
* @param {Mit_License_SummaryInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const mit_license_summary = /** @type {((inputs?: Mit_License_SummaryInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Mit_License_SummaryInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.mit_license_summary(inputs)
	if (locale === "ko") return __ko.mit_license_summary(inputs)
	if (locale === "es") return __es.mit_license_summary(inputs)
	return __en.mit_license_summary(inputs)
});
/**
* | output |
* | --- |
* | "Monthly" |
*
* @param {MonthlyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const monthly = /** @type {((inputs?: MonthlyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<MonthlyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.monthly(inputs)
	if (locale === "ko") return __ko.monthly(inputs)
	if (locale === "es") return __es.monthly(inputs)
	return __en.monthly(inputs)
});
/**
* | output |
* | --- |
* | "monthly" |
*
* @param {Monthly_LowercaseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const monthly_lowercase = /** @type {((inputs?: Monthly_LowercaseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Monthly_LowercaseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.monthly_lowercase(inputs)
	if (locale === "ko") return __ko.monthly_lowercase(inputs)
	if (locale === "es") return __es.monthly_lowercase(inputs)
	return __en.monthly_lowercase(inputs)
});
/**
* | output |
* | --- |
* | "more" |
*
* @param {MoreInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const more = /** @type {((inputs?: MoreInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<MoreInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.more(inputs)
	if (locale === "ko") return __ko.more(inputs)
	if (locale === "es") return __es.more(inputs)
	return __en.more(inputs)
});
/**
* | output |
* | --- |
* | "Native" |
*
* @param {NativeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const native = /** @type {((inputs?: NativeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<NativeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.native(inputs)
	if (locale === "ko") return __ko.native(inputs)
	if (locale === "es") return __es.native(inputs)
	return __en.native(inputs)
});
/**
* | output |
* | --- |
* | "Needs an API key: add it with the key button." |
*
* @param {Needs_Api_Key_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const needs_api_key_hint = /** @type {((inputs?: Needs_Api_Key_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Needs_Api_Key_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.needs_api_key_hint(inputs)
	if (locale === "ko") return __ko.needs_api_key_hint(inputs)
	if (locale === "es") return __es.needs_api_key_hint(inputs)
	return __en.needs_api_key_hint(inputs)
});
/**
* | output |
* | --- |
* | "An update" |
*
* @param {New_UpdateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const new_update = /** @type {((inputs?: New_UpdateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<New_UpdateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.new_update(inputs)
	if (locale === "ko") return __ko.new_update(inputs)
	if (locale === "es") return __es.new_update(inputs)
	return __en.new_update(inputs)
});
/**
* | output |
* | --- |
* | "The new version of AI Usage is ready to install." |
*
* @param {New_Version_ReadyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const new_version_ready = /** @type {((inputs?: New_Version_ReadyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<New_Version_ReadyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.new_version_ready(inputs)
	if (locale === "ko") return __ko.new_version_ready(inputs)
	if (locale === "es") return __es.new_version_ready(inputs)
	return __en.new_version_ready(inputs)
});
/**
* | output |
* | --- |
* | "A new version of AI Usage is out. It can't install itself here, so get it from the release page." |
*
* @param {New_Version_UninstallableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const new_version_uninstallable = /** @type {((inputs?: New_Version_UninstallableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<New_Version_UninstallableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.new_version_uninstallable(inputs)
	if (locale === "ko") return __ko.new_version_uninstallable(inputs)
	if (locale === "es") return __es.new_version_uninstallable(inputs)
	return __en.new_version_uninstallable(inputs)
});
/**
* | output |
* | --- |
* | "Next Provider" |
*
* @param {Next_ProviderInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const next_provider = /** @type {((inputs?: Next_ProviderInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Next_ProviderInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.next_provider(inputs)
	if (locale === "ko") return __ko.next_provider(inputs)
	if (locale === "es") return __es.next_provider(inputs)
	return __en.next_provider(inputs)
});
/**
* | output |
* | --- |
* | "Next update in {duration}" |
*
* @param {Next_Update_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const next_update_in = /** @type {((inputs: Next_Update_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Next_Update_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.next_update_in(inputs)
	if (locale === "ko") return __ko.next_update_in(inputs)
	if (locale === "es") return __es.next_update_in(inputs)
	return __en.next_update_in(inputs)
});
/**
* | output |
* | --- |
* | "No Answer" |
*
* @param {No_AnswerInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_answer = /** @type {((inputs?: No_AnswerInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_AnswerInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_answer(inputs)
	if (locale === "ko") return __ko.no_answer(inputs)
	if (locale === "es") return __es.no_answer(inputs)
	return __en.no_answer(inputs)
});
/**
* | output |
* | --- |
* | "No API key" |
*
* @param {No_Api_KeyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_api_key = /** @type {((inputs?: No_Api_KeyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_Api_KeyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_api_key(inputs)
	if (locale === "ko") return __ko.no_api_key(inputs)
	if (locale === "es") return __es.no_api_key(inputs)
	return __en.no_api_key(inputs)
});
/**
* | output |
* | --- |
* | "No details were given." |
*
* @param {No_Details_GivenInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_details_given = /** @type {((inputs?: No_Details_GivenInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_Details_GivenInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_details_given(inputs)
	if (locale === "ko") return __ko.no_details_given(inputs)
	if (locale === "es") return __es.no_details_given(inputs)
	return __en.no_details_given(inputs)
});
/**
* | output |
* | --- |
* | "No providers detected" |
*
* @param {No_Providers_DetectedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_providers_detected = /** @type {((inputs?: No_Providers_DetectedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_Providers_DetectedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_providers_detected(inputs)
	if (locale === "ko") return __ko.no_providers_detected(inputs)
	if (locale === "es") return __es.no_providers_detected(inputs)
	return __en.no_providers_detected(inputs)
});
/**
* | output |
* | --- |
* | "No providers enabled" |
*
* @param {No_Providers_EnabledInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_providers_enabled = /** @type {((inputs?: No_Providers_EnabledInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_Providers_EnabledInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_providers_enabled(inputs)
	if (locale === "ko") return __ko.no_providers_enabled(inputs)
	if (locale === "es") return __es.no_providers_enabled(inputs)
	return __en.no_providers_enabled(inputs)
});
/**
* | output |
* | --- |
* | "No providers enabled. Open the TUI and turn one on in Settings." |
*
* @param {No_Providers_Enabled_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_providers_enabled_hint = /** @type {((inputs?: No_Providers_Enabled_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_Providers_Enabled_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_providers_enabled_hint(inputs)
	if (locale === "ko") return __ko.no_providers_enabled_hint(inputs)
	if (locale === "es") return __es.no_providers_enabled_hint(inputs)
	return __en.no_providers_enabled_hint(inputs)
});
/**
* | output |
* | --- |
* | "No providers shown" |
*
* @param {No_Providers_ShownInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_providers_shown = /** @type {((inputs?: No_Providers_ShownInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_Providers_ShownInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_providers_shown(inputs)
	if (locale === "ko") return __ko.no_providers_shown(inputs)
	if (locale === "es") return __es.no_providers_shown(inputs)
	return __en.no_providers_shown(inputs)
});
/**
* | output |
* | --- |
* | "No usage or balance data yet." |
*
* @param {No_Usage_Or_Balance_Data_YetInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const no_usage_or_balance_data_yet = /** @type {((inputs?: No_Usage_Or_Balance_Data_YetInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<No_Usage_Or_Balance_Data_YetInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.no_usage_or_balance_data_yet(inputs)
	if (locale === "ko") return __ko.no_usage_or_balance_data_yet(inputs)
	if (locale === "es") return __es.no_usage_or_balance_data_yet(inputs)
	return __en.no_usage_or_balance_data_yet(inputs)
});
/**
* | output |
* | --- |
* | "None" |
*
* @param {NoneInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const none = /** @type {((inputs?: NoneInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<NoneInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.none(inputs)
	if (locale === "ko") return __ko.none(inputs)
	if (locale === "es") return __es.none(inputs)
	return __en.none(inputs)
});
/**
* | output |
* | --- |
* | "Not checked yet" |
*
* @param {Not_Checked_YetInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const not_checked_yet = /** @type {((inputs?: Not_Checked_YetInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Not_Checked_YetInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.not_checked_yet(inputs)
	if (locale === "ko") return __ko.not_checked_yet(inputs)
	if (locale === "es") return __es.not_checked_yet(inputs)
	return __en.not_checked_yet(inputs)
});
/**
* | output |
* | --- |
* | "Not signed in" |
*
* @param {Not_Signed_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const not_signed_in = /** @type {((inputs?: Not_Signed_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Not_Signed_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.not_signed_in(inputs)
	if (locale === "ko") return __ko.not_signed_in(inputs)
	if (locale === "es") return __es.not_signed_in(inputs)
	return __en.not_signed_in(inputs)
});
/**
* | output |
* | --- |
* | "Notifications" |
*
* @param {NotificationsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const notifications = /** @type {((inputs?: NotificationsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<NotificationsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.notifications(inputs)
	if (locale === "ko") return __ko.notifications(inputs)
	if (locale === "es") return __es.notifications(inputs)
	return __en.notifications(inputs)
});
/**
* | output |
* | --- |
* | "Notify me" |
*
* @param {Notify_MeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const notify_me = /** @type {((inputs?: Notify_MeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Notify_MeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.notify_me(inputs)
	if (locale === "ko") return __ko.notify_me(inputs)
	if (locale === "es") return __es.notify_me(inputs)
	return __en.notify_me(inputs)
});
/**
* | output |
* | --- |
* | "now" |
*
* @param {NowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const now = /** @type {((inputs?: NowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<NowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.now(inputs)
	if (locale === "ko") return __ko.now(inputs)
	if (locale === "es") return __es.now(inputs)
	return __en.now(inputs)
});
/**
* | output |
* | --- |
* | "Off" |
*
* @param {OffInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const off = /** @type {((inputs?: OffInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<OffInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.off(inputs)
	if (locale === "ko") return __ko.off(inputs)
	if (locale === "es") return __es.off(inputs)
	return __en.off(inputs)
});
/**
* | output |
* | --- |
* | "OK" |
*
* @param {OkInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const ok = /** @type {((inputs?: OkInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<OkInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.ok(inputs)
	if (locale === "ko") return __ko.ok(inputs)
	if (locale === "es") return __es.ok(inputs)
	return __en.ok(inputs)
});
/**
* | output |
* | --- |
* | "On" |
*
* @param {OnInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const on = /** @type {((inputs?: OnInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<OnInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.on(inputs)
	if (locale === "ko") return __ko.on(inputs)
	if (locale === "es") return __es.on(inputs)
	return __en.on(inputs)
});
/**
* | output |
* | --- |
* | "On Demand" |
*
* @param {On_DemandInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const on_demand = /** @type {((inputs?: On_DemandInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<On_DemandInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.on_demand(inputs)
	if (locale === "ko") return __ko.on_demand(inputs)
	if (locale === "es") return __es.on_demand(inputs)
	return __en.on_demand(inputs)
});
/**
* | output |
* | --- |
* | "Open" |
*
* @param {OpenInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const open = /** @type {((inputs?: OpenInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<OpenInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.open(inputs)
	if (locale === "ko") return __ko.open(inputs)
	if (locale === "es") return __es.open(inputs)
	return __en.open(inputs)
});
/**
* | output |
* | --- |
* | "Open Customize" |
*
* @param {Open_CustomizeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const open_customize = /** @type {((inputs?: Open_CustomizeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Open_CustomizeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.open_customize(inputs)
	if (locale === "ko") return __ko.open_customize(inputs)
	if (locale === "es") return __es.open_customize(inputs)
	return __en.open_customize(inputs)
});
/**
* | output |
* | --- |
* | "Open source, by {owner} and contributors." |
*
* @param {Open_Source_ByInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const open_source_by = /** @type {((inputs: Open_Source_ByInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Open_Source_ByInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.open_source_by(inputs)
	if (locale === "ko") return __ko.open_source_by(inputs)
	if (locale === "es") return __es.open_source_by(inputs)
	return __en.open_source_by(inputs)
});
/**
* | output |
* | --- |
* | "Open TUI" |
*
* @param {Open_TuiInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const open_tui = /** @type {((inputs?: Open_TuiInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Open_TuiInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.open_tui(inputs)
	if (locale === "ko") return __ko.open_tui(inputs)
	if (locale === "es") return __es.open_tui(inputs)
	return __en.open_tui(inputs)
});
/**
* | output |
* | --- |
* | "Open TUI → Settings to sign in." |
*
* @param {Open_Tui_Settings_To_Sign_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const open_tui_settings_to_sign_in = /** @type {((inputs?: Open_Tui_Settings_To_Sign_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Open_Tui_Settings_To_Sign_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.open_tui_settings_to_sign_in(inputs)
	if (locale === "ko") return __ko.open_tui_settings_to_sign_in(inputs)
	if (locale === "es") return __es.open_tui_settings_to_sign_in(inputs)
	return __en.open_tui_settings_to_sign_in(inputs)
});
/**
* | output |
* | --- |
* | "Options" |
*
* @param {OptionsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const options = /** @type {((inputs?: OptionsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<OptionsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.options(inputs)
	if (locale === "ko") return __ko.options(inputs)
	if (locale === "es") return __es.options(inputs)
	return __en.options(inputs)
});
/**
* | output |
* | --- |
* | "On this pace, {percent}% of the quota is used by the reset" |
*
* @param {Pace_By_ResetInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const pace_by_reset = /** @type {((inputs: Pace_By_ResetInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Pace_By_ResetInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.pace_by_reset(inputs)
	if (locale === "ko") return __ko.pace_by_reset(inputs)
	if (locale === "es") return __es.pace_by_reset(inputs)
	return __en.pace_by_reset(inputs)
});
/**
* | output |
* | --- |
* | "The pace shows after the first {duration} of each window." |
*
* @param {Pace_Shows_After_FirstInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const pace_shows_after_first = /** @type {((inputs: Pace_Shows_After_FirstInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Pace_Shows_After_FirstInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.pace_shows_after_first(inputs)
	if (locale === "ko") return __ko.pace_shows_after_first(inputs)
	if (locale === "es") return __es.pace_shows_after_first(inputs)
	return __en.pace_shows_after_first(inputs)
});
/**
* | output |
* | --- |
* | "{percent}% left" |
*
* @param {Percent_LeftInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const percent_left = /** @type {((inputs: Percent_LeftInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Percent_LeftInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.percent_left(inputs)
	if (locale === "ko") return __ko.percent_left(inputs)
	if (locale === "es") return __es.percent_left(inputs)
	return __en.percent_left(inputs)
});
/**
* | output |
* | --- |
* | "~{percent}% left at reset" |
*
* @param {Percent_Left_At_ResetInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const percent_left_at_reset = /** @type {((inputs: Percent_Left_At_ResetInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Percent_Left_At_ResetInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.percent_left_at_reset(inputs)
	if (locale === "ko") return __ko.percent_left_at_reset(inputs)
	if (locale === "es") return __es.percent_left_at_reset(inputs)
	return __en.percent_left_at_reset(inputs)
});
/**
* | output |
* | --- |
* | "~{percent}% over pace" |
*
* @param {Percent_Over_PaceInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const percent_over_pace = /** @type {((inputs: Percent_Over_PaceInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Percent_Over_PaceInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.percent_over_pace(inputs)
	if (locale === "ko") return __ko.percent_over_pace(inputs)
	if (locale === "es") return __es.percent_over_pace(inputs)
	return __en.percent_over_pace(inputs)
});
/**
* | output |
* | --- |
* | "~{percent}% spare" |
*
* @param {Percent_SpareInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const percent_spare = /** @type {((inputs: Percent_SpareInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Percent_SpareInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.percent_spare(inputs)
	if (locale === "ko") return __ko.percent_spare(inputs)
	if (locale === "es") return __es.percent_spare(inputs)
	return __en.percent_spare(inputs)
});
/**
* | output |
* | --- |
* | "{percent}% used" |
*
* @param {Percent_UsedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const percent_used = /** @type {((inputs: Percent_UsedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Percent_UsedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.percent_used(inputs)
	if (locale === "ko") return __ko.percent_used(inputs)
	if (locale === "es") return __es.percent_used(inputs)
	return __en.percent_used(inputs)
});
/**
* | output |
* | --- |
* | "Popover Style" |
*
* @param {Popover_StyleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const popover_style = /** @type {((inputs?: Popover_StyleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Popover_StyleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.popover_style(inputs)
	if (locale === "ko") return __ko.popover_style(inputs)
	if (locale === "es") return __es.popover_style(inputs)
	return __en.popover_style(inputs)
});
/**
* | output |
* | --- |
* | "Classic shows solid cards with pacing and reset details. Native follows your system's look: glass on macOS, Fluent on Windows." |
*
* @param {Popover_Style_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const popover_style_hint = /** @type {((inputs?: Popover_Style_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Popover_Style_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.popover_style_hint(inputs)
	if (locale === "ko") return __ko.popover_style_hint(inputs)
	if (locale === "es") return __es.popover_style_hint(inputs)
	return __en.popover_style_hint(inputs)
});
/**
* | output |
* | --- |
* | "Popover Width" |
*
* @param {Popover_WidthInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const popover_width = /** @type {((inputs?: Popover_WidthInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Popover_WidthInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.popover_width(inputs)
	if (locale === "ko") return __ko.popover_width(inputs)
	if (locale === "es") return __es.popover_width(inputs)
	return __en.popover_width(inputs)
});
/**
* | output |
* | --- |
* | "From three quarters to three times this style's own width, in points. Hold an arrow to go faster; the reset arrow restores the original." |
*
* @param {Popover_Width_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const popover_width_hint = /** @type {((inputs?: Popover_Width_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Popover_Width_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.popover_width_hint(inputs)
	if (locale === "ko") return __ko.popover_width_hint(inputs)
	if (locale === "es") return __es.popover_width_hint(inputs)
	return __en.popover_width_hint(inputs)
});
/**
* | output |
* | --- |
* | "Preferences" |
*
* @param {PreferencesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const preferences = /** @type {((inputs?: PreferencesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<PreferencesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.preferences(inputs)
	if (locale === "ko") return __ko.preferences(inputs)
	if (locale === "es") return __es.preferences(inputs)
	return __en.preferences(inputs)
});
/**
* | output |
* | --- |
* | "Press keys" |
*
* @param {Press_KeysInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const press_keys = /** @type {((inputs?: Press_KeysInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Press_KeysInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.press_keys(inputs)
	if (locale === "ko") return __ko.press_keys(inputs)
	if (locale === "es") return __es.press_keys(inputs)
	return __en.press_keys(inputs)
});
/**
* | output |
* | --- |
* | "Press keys…" |
*
* @param {Press_Keys_EllipsisInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const press_keys_ellipsis = /** @type {((inputs?: Press_Keys_EllipsisInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Press_Keys_EllipsisInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.press_keys_ellipsis(inputs)
	if (locale === "ko") return __ko.press_keys_ellipsis(inputs)
	if (locale === "es") return __es.press_keys_ellipsis(inputs)
	return __en.press_keys_ellipsis(inputs)
});
/**
* | output |
* | --- |
* | "Provider" |
*
* @param {ProviderInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider = /** @type {((inputs?: ProviderInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ProviderInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider(inputs)
	if (locale === "ko") return __ko.provider(inputs)
	if (locale === "es") return __es.provider(inputs)
	return __en.provider(inputs)
});
/**
* | output |
* | --- |
* | "Add key" |
*
* @param {Provider_Add_KeyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_add_key = /** @type {((inputs?: Provider_Add_KeyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_Add_KeyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_add_key(inputs)
	if (locale === "ko") return __ko.provider_add_key(inputs)
	if (locale === "es") return __es.provider_add_key(inputs)
	return __en.provider_add_key(inputs)
});
/**
* | output |
* | --- |
* | "Enable" |
*
* @param {Provider_EnableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_enable = /** @type {((inputs?: Provider_EnableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_EnableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_enable(inputs)
	if (locale === "ko") return __ko.provider_enable(inputs)
	if (locale === "es") return __es.provider_enable(inputs)
	return __en.provider_enable(inputs)
});
/**
* | output |
* | --- |
* | "Provider is unavailable" |
*
* @param {Provider_Is_UnavailableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_is_unavailable = /** @type {((inputs?: Provider_Is_UnavailableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_Is_UnavailableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_is_unavailable(inputs)
	if (locale === "ko") return __ko.provider_is_unavailable(inputs)
	if (locale === "es") return __es.provider_is_unavailable(inputs)
	return __en.provider_is_unavailable(inputs)
});
/**
* | output |
* | --- |
* | "Off" |
*
* @param {Provider_OffInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_off = /** @type {((inputs?: Provider_OffInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_OffInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_off(inputs)
	if (locale === "ko") return __ko.provider_off(inputs)
	if (locale === "es") return __es.provider_off(inputs)
	return __en.provider_off(inputs)
});
/**
* | output |
* | --- |
* | "Off — credential found" |
*
* @param {Provider_Off_ReadyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_off_ready = /** @type {((inputs?: Provider_Off_ReadyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_Off_ReadyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_off_ready(inputs)
	if (locale === "ko") return __ko.provider_off_ready(inputs)
	if (locale === "es") return __es.provider_off_ready(inputs)
	return __en.provider_off_ready(inputs)
});
/**
* | output |
* | --- |
* | "Open app" |
*
* @param {Provider_Open_AppInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_open_app = /** @type {((inputs?: Provider_Open_AppInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_Open_AppInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_open_app(inputs)
	if (locale === "ko") return __ko.provider_open_app(inputs)
	if (locale === "es") return __es.provider_open_app(inputs)
	return __en.provider_open_app(inputs)
});
/**
* | output |
* | --- |
* | "Signed in" |
*
* @param {Provider_ReadyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_ready = /** @type {((inputs?: Provider_ReadyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_ReadyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_ready(inputs)
	if (locale === "ko") return __ko.provider_ready(inputs)
	if (locale === "es") return __es.provider_ready(inputs)
	return __en.provider_ready(inputs)
});
/**
* | output |
* | --- |
* | "Sign in" |
*
* @param {Provider_Sign_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const provider_sign_in = /** @type {((inputs?: Provider_Sign_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Provider_Sign_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.provider_sign_in(inputs)
	if (locale === "ko") return __ko.provider_sign_in(inputs)
	if (locale === "es") return __es.provider_sign_in(inputs)
	return __en.provider_sign_in(inputs)
});
/**
* | output |
* | --- |
* | "Providers" |
*
* @param {ProvidersInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const providers = /** @type {((inputs?: ProvidersInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ProvidersInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.providers(inputs)
	if (locale === "ko") return __ko.providers(inputs)
	if (locale === "es") return __es.providers(inputs)
	return __en.providers(inputs)
});
/**
* | output |
* | --- |
* | "Quattro" |
*
* @param {QuattroInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const quattro = /** @type {((inputs?: QuattroInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<QuattroInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.quattro(inputs)
	if (locale === "ko") return __ko.quattro(inputs)
	if (locale === "es") return __es.quattro(inputs)
	return __en.quattro(inputs)
});
/**
* | output |
* | --- |
* | "Quit" |
*
* @param {QuitInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const quit = /** @type {((inputs?: QuitInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<QuitInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.quit(inputs)
	if (locale === "ko") return __ko.quit(inputs)
	if (locale === "es") return __es.quit(inputs)
	return __en.quit(inputs)
});
/**
* | output |
* | --- |
* | "Quota alerts" |
*
* @param {Quota_AlertsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const quota_alerts = /** @type {((inputs?: Quota_AlertsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Quota_AlertsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.quota_alerts(inputs)
	if (locale === "ko") return __ko.quota_alerts(inputs)
	if (locale === "es") return __es.quota_alerts(inputs)
	return __en.quota_alerts(inputs)
});
/**
* | output |
* | --- |
* | "System notifications for quota limits and expiring reset credits." |
*
* @param {Quota_Alerts_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const quota_alerts_hint = /** @type {((inputs?: Quota_Alerts_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Quota_Alerts_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.quota_alerts_hint(inputs)
	if (locale === "ko") return __ko.quota_alerts_hint(inputs)
	if (locale === "es") return __es.quota_alerts_hint(inputs)
	return __en.quota_alerts_hint(inputs)
});
/**
* | output |
* | --- |
* | "Rate Limit Resets" |
*
* @param {Rate_Limit_ResetsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const rate_limit_resets = /** @type {((inputs?: Rate_Limit_ResetsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Rate_Limit_ResetsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.rate_limit_resets(inputs)
	if (locale === "ko") return __ko.rate_limit_resets(inputs)
	if (locale === "es") return __es.rate_limit_resets(inputs)
	return __en.rate_limit_resets(inputs)
});
/**
* | output |
* | --- |
* | "AI Usage {version} is ready to install." |
*
* @param {Ready_To_InstallInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const ready_to_install = /** @type {((inputs: Ready_To_InstallInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Ready_To_InstallInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.ready_to_install(inputs)
	if (locale === "ko") return __ko.ready_to_install(inputs)
	if (locale === "es") return __es.ready_to_install(inputs)
	return __en.ready_to_install(inputs)
});
/**
* | output |
* | --- |
* | "Recent models" |
*
* @param {Recent_ModelsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const recent_models = /** @type {((inputs?: Recent_ModelsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Recent_ModelsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.recent_models(inputs)
	if (locale === "ko") return __ko.recent_models(inputs)
	if (locale === "es") return __es.recent_models(inputs)
	return __en.recent_models(inputs)
});
/**
* | output |
* | --- |
* | "Refresh" |
*
* @param {RefreshInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const refresh = /** @type {((inputs?: RefreshInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<RefreshInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.refresh(inputs)
	if (locale === "ko") return __ko.refresh(inputs)
	if (locale === "es") return __es.refresh(inputs)
	return __en.refresh(inputs)
});
/**
* | output |
* | --- |
* | "Refresh Every" |
*
* @param {Refresh_EveryInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const refresh_every = /** @type {((inputs?: Refresh_EveryInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Refresh_EveryInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.refresh_every(inputs)
	if (locale === "ko") return __ko.refresh_every(inputs)
	if (locale === "es") return __es.refresh_every(inputs)
	return __en.refresh_every(inputs)
});
/**
* | output |
* | --- |
* | "How often the tray fetches a fresh reading from each provider." |
*
* @param {Refresh_Interval_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const refresh_interval_hint = /** @type {((inputs?: Refresh_Interval_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Refresh_Interval_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.refresh_interval_hint(inputs)
	if (locale === "ko") return __ko.refresh_interval_hint(inputs)
	if (locale === "es") return __es.refresh_interval_hint(inputs)
	return __en.refresh_interval_hint(inputs)
});
/**
* | output |
* | --- |
* | "Refresh now" |
*
* @param {Refresh_NowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const refresh_now = /** @type {((inputs?: Refresh_NowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Refresh_NowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.refresh_now(inputs)
	if (locale === "ko") return __ko.refresh_now(inputs)
	if (locale === "es") return __es.refresh_now(inputs)
	return __en.refresh_now(inputs)
});
/**
* | output |
* | --- |
* | "Refresh to check your installed providers." |
*
* @param {Refresh_To_Detect_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const refresh_to_detect_hint = /** @type {((inputs?: Refresh_To_Detect_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Refresh_To_Detect_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.refresh_to_detect_hint(inputs)
	if (locale === "ko") return __ko.refresh_to_detect_hint(inputs)
	if (locale === "es") return __es.refresh_to_detect_hint(inputs)
	return __en.refresh_to_detect_hint(inputs)
});
/**
* | output |
* | --- |
* | "Regenerates {amount} {exact}" |
*
* @param {Regenerates_AtInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const regenerates_at = /** @type {((inputs: Regenerates_AtInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Regenerates_AtInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.regenerates_at(inputs)
	if (locale === "ko") return __ko.regenerates_at(inputs)
	if (locale === "es") return __es.regenerates_at(inputs)
	return __en.regenerates_at(inputs)
});
/**
* | output |
* | --- |
* | "Regenerates {amount} in {duration}" |
*
* @param {Regenerates_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const regenerates_in = /** @type {((inputs: Regenerates_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Regenerates_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.regenerates_in(inputs)
	if (locale === "ko") return __ko.regenerates_in(inputs)
	if (locale === "es") return __es.regenerates_in(inputs)
	return __en.regenerates_in(inputs)
});
/**
* | output |
* | --- |
* | "Release Notes" |
*
* @param {Release_NotesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const release_notes = /** @type {((inputs?: Release_NotesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Release_NotesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.release_notes(inputs)
	if (locale === "ko") return __ko.release_notes(inputs)
	if (locale === "es") return __es.release_notes(inputs)
	return __en.release_notes(inputs)
});
/**
* | output |
* | --- |
* | "Remind me later" |
*
* @param {Remind_Me_LaterInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const remind_me_later = /** @type {((inputs?: Remind_Me_LaterInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Remind_Me_LaterInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.remind_me_later(inputs)
	if (locale === "ko") return __ko.remind_me_later(inputs)
	if (locale === "es") return __es.remind_me_later(inputs)
	return __en.remind_me_later(inputs)
});
/**
* | output |
* | --- |
* | "Reorder" |
*
* @param {ReorderInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const reorder = /** @type {((inputs?: ReorderInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ReorderInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.reorder(inputs)
	if (locale === "ko") return __ko.reorder(inputs)
	if (locale === "es") return __es.reorder(inputs)
	return __en.reorder(inputs)
});
/**
* | output |
* | --- |
* | "Report an Issue" |
*
* @param {Report_IssueInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const report_issue = /** @type {((inputs?: Report_IssueInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Report_IssueInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.report_issue(inputs)
	if (locale === "ko") return __ko.report_issue(inputs)
	if (locale === "es") return __es.report_issue(inputs)
	return __en.report_issue(inputs)
});
/**
* | output |
* | --- |
* | "Reset" |
*
* @param {ResetInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const reset = /** @type {((inputs?: ResetInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ResetInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.reset(inputs)
	if (locale === "ko") return __ko.reset(inputs)
	if (locale === "es") return __es.reset(inputs)
	return __en.reset(inputs)
});
/**
* | output |
* | --- |
* | "Reset All Customization" |
*
* @param {Reset_All_CustomizationInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const reset_all_customization = /** @type {((inputs?: Reset_All_CustomizationInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Reset_All_CustomizationInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.reset_all_customization(inputs)
	if (locale === "ko") return __ko.reset_all_customization(inputs)
	if (locale === "es") return __es.reset_all_customization(inputs)
	return __en.reset_all_customization(inputs)
});
/**
* | output |
* | --- |
* | "Reset Times" |
*
* @param {Reset_TimesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const reset_times = /** @type {((inputs?: Reset_TimesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Reset_TimesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.reset_times(inputs)
	if (locale === "ko") return __ko.reset_times(inputs)
	if (locale === "es") return __es.reset_times(inputs)
	return __en.reset_times(inputs)
});
/**
* | output |
* | --- |
* | "Countdown reads “Resets in 6d”. Exact time reads the clock, like “today at 6:38 PM”." |
*
* @param {Reset_Times_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const reset_times_hint = /** @type {((inputs?: Reset_Times_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Reset_Times_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.reset_times_hint(inputs)
	if (locale === "ko") return __ko.reset_times_hint(inputs)
	if (locale === "es") return __es.reset_times_hint(inputs)
	return __en.reset_times_hint(inputs)
});
/**
* | output |
* | --- |
* | "Resets" |
*
* @param {ResetsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const resets = /** @type {((inputs?: ResetsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ResetsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.resets(inputs)
	if (locale === "ko") return __ko.resets(inputs)
	if (locale === "es") return __es.resets(inputs)
	return __en.resets(inputs)
});
/**
* | output |
* | --- |
* | "Resets {exact}" |
*
* @param {Resets_AtInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const resets_at = /** @type {((inputs: Resets_AtInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Resets_AtInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.resets_at(inputs)
	if (locale === "ko") return __ko.resets_at(inputs)
	if (locale === "es") return __es.resets_at(inputs)
	return __en.resets_at(inputs)
});
/**
* | output |
* | --- |
* | "Resets in {duration}" |
*
* @param {Resets_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const resets_in = /** @type {((inputs: Resets_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Resets_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.resets_in(inputs)
	if (locale === "ko") return __ko.resets_in(inputs)
	if (locale === "es") return __es.resets_in(inputs)
	return __en.resets_in(inputs)
});
/**
* | output |
* | --- |
* | "Restore original width" |
*
* @param {Restore_Popover_WidthInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const restore_popover_width = /** @type {((inputs?: Restore_Popover_WidthInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Restore_Popover_WidthInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.restore_popover_width(inputs)
	if (locale === "ko") return __ko.restore_popover_width(inputs)
	if (locale === "es") return __es.restore_popover_width(inputs)
	return __en.restore_popover_width(inputs)
});
/**
* | output |
* | --- |
* | "Retrying automatically in {duration}." |
*
* @param {Retrying_Automatically_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const retrying_automatically_in = /** @type {((inputs: Retrying_Automatically_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Retrying_Automatically_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.retrying_automatically_in(inputs)
	if (locale === "ko") return __ko.retrying_automatically_in(inputs)
	if (locale === "es") return __es.retrying_automatically_in(inputs)
	return __en.retrying_automatically_in(inputs)
});
/**
* | output |
* | --- |
* | "The same readings power the ai-usagebar CLI, the terminal TUI and the Waybar, GNOME and KDE widgets." |
*
* @param {Same_Readings_PowerInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const same_readings_power = /** @type {((inputs?: Same_Readings_PowerInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Same_Readings_PowerInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.same_readings_power(inputs)
	if (locale === "ko") return __ko.same_readings_power(inputs)
	if (locale === "es") return __es.same_readings_power(inputs)
	return __en.same_readings_power(inputs)
});
/**
* | output |
* | --- |
* | "Session" |
*
* @param {SessionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const session = /** @type {((inputs?: SessionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<SessionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.session(inputs)
	if (locale === "ko") return __ko.session(inputs)
	if (locale === "es") return __es.session(inputs)
	return __en.session(inputs)
});
/**
* | output |
* | --- |
* | "Set global shortcut" |
*
* @param {Set_Global_ShortcutInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const set_global_shortcut = /** @type {((inputs?: Set_Global_ShortcutInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Set_Global_ShortcutInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.set_global_shortcut(inputs)
	if (locale === "ko") return __ko.set_global_shortcut(inputs)
	if (locale === "es") return __es.set_global_shortcut(inputs)
	return __en.set_global_shortcut(inputs)
});
/**
* | output |
* | --- |
* | "Settings" |
*
* @param {SettingsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const settings = /** @type {((inputs?: SettingsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<SettingsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.settings(inputs)
	if (locale === "ko") return __ko.settings(inputs)
	if (locale === "es") return __es.settings(inputs)
	return __en.settings(inputs)
});
/**
* | output |
* | --- |
* | "Press the new shortcut, Escape to cancel" |
*
* @param {Shortcut_Recording_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const shortcut_recording_hint = /** @type {((inputs?: Shortcut_Recording_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Shortcut_Recording_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.shortcut_recording_hint(inputs)
	if (locale === "ko") return __ko.shortcut_recording_hint(inputs)
	if (locale === "es") return __es.shortcut_recording_hint(inputs)
	return __en.shortcut_recording_hint(inputs)
});
/**
* | output |
* | --- |
* | "Show" |
*
* @param {ShowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show = /** @type {((inputs?: ShowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ShowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show(inputs)
	if (locale === "ko") return __ko.show(inputs)
	if (locale === "es") return __es.show(inputs)
	return __en.show(inputs)
});
/**
* | output |
* | --- |
* | "show expiry dates" |
*
* @param {Show_Expiry_DatesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show_expiry_dates = /** @type {((inputs?: Show_Expiry_DatesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Show_Expiry_DatesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show_expiry_dates(inputs)
	if (locale === "ko") return __ko.show_expiry_dates(inputs)
	if (locale === "es") return __es.show_expiry_dates(inputs)
	return __en.show_expiry_dates(inputs)
});
/**
* | output |
* | --- |
* | "Show key" |
*
* @param {Show_KeyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show_key = /** @type {((inputs?: Show_KeyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Show_KeyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show_key(inputs)
	if (locale === "ko") return __ko.show_key(inputs)
	if (locale === "es") return __es.show_key(inputs)
	return __en.show_key(inputs)
});
/**
* | output |
* | --- |
* | "Show less" |
*
* @param {Show_LessInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show_less = /** @type {((inputs?: Show_LessInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Show_LessInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show_less(inputs)
	if (locale === "ko") return __ko.show_less(inputs)
	if (locale === "es") return __es.show_less(inputs)
	return __en.show_less(inputs)
});
/**
* | output |
* | --- |
* | "Show more" |
*
* @param {Show_MoreInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show_more = /** @type {((inputs?: Show_MoreInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Show_MoreInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show_more(inputs)
	if (locale === "ko") return __ko.show_more(inputs)
	if (locale === "es") return __es.show_more(inputs)
	return __en.show_more(inputs)
});
/**
* | output |
* | --- |
* | "Show on demand" |
*
* @param {Show_On_DemandInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show_on_demand = /** @type {((inputs?: Show_On_DemandInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Show_On_DemandInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show_on_demand(inputs)
	if (locale === "ko") return __ko.show_on_demand(inputs)
	if (locale === "es") return __es.show_on_demand(inputs)
	return __en.show_on_demand(inputs)
});
/**
* | output |
* | --- |
* | "Show Usage As" |
*
* @param {Show_Usage_AsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show_usage_as = /** @type {((inputs?: Show_Usage_AsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Show_Usage_AsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show_usage_as(inputs)
	if (locale === "ko") return __ko.show_usage_as(inputs)
	if (locale === "es") return __es.show_usage_as(inputs)
	return __en.show_usage_as(inputs)
});
/**
* | output |
* | --- |
* | "Used fills the bar with what is spent. Left fills it with what remains." |
*
* @param {Show_Usage_As_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const show_usage_as_hint = /** @type {((inputs?: Show_Usage_As_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Show_Usage_As_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.show_usage_as_hint(inputs)
	if (locale === "ko") return __ko.show_usage_as_hint(inputs)
	if (locale === "es") return __es.show_usage_as_hint(inputs)
	return __en.show_usage_as_hint(inputs)
});
/**
* | output |
* | --- |
* | "Asking {issuer} for a sign-in code…" |
*
* @param {Sign_In_AskingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_asking = /** @type {((inputs: Sign_In_AskingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_AskingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_asking(inputs)
	if (locale === "ko") return __ko.sign_in_asking(inputs)
	if (locale === "es") return __es.sign_in_asking(inputs)
	return __en.sign_in_asking(inputs)
});
/**
* | output |
* | --- |
* | "{provider}'s command-line tool isn't installed here. Install it, or sign in from the terminal." |
*
* @param {Sign_In_Cli_MissingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_cli_missing = /** @type {((inputs: Sign_In_Cli_MissingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Cli_MissingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_cli_missing(inputs)
	if (locale === "ko") return __ko.sign_in_cli_missing(inputs)
	if (locale === "es") return __es.sign_in_cli_missing(inputs)
	return __en.sign_in_cli_missing(inputs)
});
/**
* | output |
* | --- |
* | "The code expired before it was approved." |
*
* @param {Sign_In_Code_ExpiredInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_code_expired = /** @type {((inputs?: Sign_In_Code_ExpiredInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Code_ExpiredInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_code_expired(inputs)
	if (locale === "ko") return __ko.sign_in_code_expired(inputs)
	if (locale === "es") return __es.sign_in_code_expired(inputs)
	return __en.sign_in_code_expired(inputs)
});
/**
* | output |
* | --- |
* | "Copied" |
*
* @param {Sign_In_CopiedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_copied = /** @type {((inputs?: Sign_In_CopiedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_CopiedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_copied(inputs)
	if (locale === "ko") return __ko.sign_in_copied(inputs)
	if (locale === "es") return __es.sign_in_copied(inputs)
	return __en.sign_in_copied(inputs)
});
/**
* | output |
* | --- |
* | "Copy" |
*
* @param {Sign_In_CopyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_copy = /** @type {((inputs?: Sign_In_CopyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_CopyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_copy(inputs)
	if (locale === "ko") return __ko.sign_in_copy(inputs)
	if (locale === "es") return __es.sign_in_copy(inputs)
	return __en.sign_in_copy(inputs)
});
/**
* | output |
* | --- |
* | "config.toml points {provider} at a login file of its own, so sign in from the terminal." |
*
* @param {Sign_In_Custom_PathInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_custom_path = /** @type {((inputs: Sign_In_Custom_PathInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Custom_PathInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_custom_path(inputs)
	if (locale === "ko") return __ko.sign_in_custom_path(inputs)
	if (locale === "es") return __es.sign_in_custom_path(inputs)
	return __en.sign_in_custom_path(inputs)
});
/**
* | output |
* | --- |
* | "The sign-in was turned down in the browser." |
*
* @param {Sign_In_DeniedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_denied = /** @type {((inputs?: Sign_In_DeniedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_DeniedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_denied(inputs)
	if (locale === "ko") return __ko.sign_in_denied(inputs)
	if (locale === "es") return __es.sign_in_denied(inputs)
	return __en.sign_in_denied(inputs)
});
/**
* | output |
* | --- |
* | "Device sign-in is off for this account. Turn it on in {account}'s security settings, or sign in from the terminal." |
*
* @param {Sign_In_Device_OffInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_device_off = /** @type {((inputs: Sign_In_Device_OffInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Device_OffInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_device_off(inputs)
	if (locale === "ko") return __ko.sign_in_device_off(inputs)
	if (locale === "es") return __es.sign_in_device_off(inputs)
	return __en.sign_in_device_off(inputs)
});
/**
* | output |
* | --- |
* | "Sign in to {provider}" |
*
* @param {Sign_In_Dialog_TitleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_dialog_title = /** @type {((inputs: Sign_In_Dialog_TitleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Dialog_TitleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_dialog_title(inputs)
	if (locale === "ko") return __ko.sign_in_dialog_title(inputs)
	if (locale === "es") return __es.sign_in_dialog_title(inputs)
	return __en.sign_in_dialog_title(inputs)
});
/**
* | output |
* | --- |
* | "Signed in to {provider}" |
*
* @param {Sign_In_DoneInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_done = /** @type {((inputs: Sign_In_DoneInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_DoneInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_done(inputs)
	if (locale === "ko") return __ko.sign_in_done(inputs)
	if (locale === "es") return __es.sign_in_done(inputs)
	return __en.sign_in_done(inputs)
});
/**
* | output |
* | --- |
* | "Open the page and enter this code:" |
*
* @param {Sign_In_Enter_CodeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_enter_code = /** @type {((inputs?: Sign_In_Enter_CodeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Enter_CodeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_enter_code(inputs)
	if (locale === "ko") return __ko.sign_in_enter_code(inputs)
	if (locale === "es") return __es.sign_in_enter_code(inputs)
	return __en.sign_in_enter_code(inputs)
});
/**
* | output |
* | --- |
* | "Sign-in expired" |
*
* @param {Sign_In_ExpiredInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_expired = /** @type {((inputs?: Sign_In_ExpiredInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_ExpiredInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_expired(inputs)
	if (locale === "ko") return __ko.sign_in_expired(inputs)
	if (locale === "es") return __es.sign_in_expired(inputs)
	return __en.sign_in_expired(inputs)
});
/**
* | output |
* | --- |
* | "Expires in {time}" |
*
* @param {Sign_In_Expires_InInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_expires_in = /** @type {((inputs: Sign_In_Expires_InInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Expires_InInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_expires_in(inputs)
	if (locale === "ko") return __ko.sign_in_expires_in(inputs)
	if (locale === "es") return __es.sign_in_expires_in(inputs)
	return __en.sign_in_expires_in(inputs)
});
/**
* | output |
* | --- |
* | "Couldn't sign in." |
*
* @param {Sign_In_FailedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_failed = /** @type {((inputs?: Sign_In_FailedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_FailedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_failed(inputs)
	if (locale === "ko") return __ko.sign_in_failed(inputs)
	if (locale === "es") return __es.sign_in_failed(inputs)
	return __en.sign_in_failed(inputs)
});
/**
* | output |
* | --- |
* | "Fetching your usage…" |
*
* @param {Sign_In_FetchingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_fetching = /** @type {((inputs?: Sign_In_FetchingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_FetchingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_fetching(inputs)
	if (locale === "ko") return __ko.sign_in_fetching(inputs)
	if (locale === "es") return __es.sign_in_fetching(inputs)
	return __en.sign_in_fetching(inputs)
});
/**
* | output |
* | --- |
* | "Get a new code" |
*
* @param {Sign_In_New_CodeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_new_code = /** @type {((inputs?: Sign_In_New_CodeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_New_CodeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_new_code(inputs)
	if (locale === "ko") return __ko.sign_in_new_code(inputs)
	if (locale === "es") return __es.sign_in_new_code(inputs)
	return __en.sign_in_new_code(inputs)
});
/**
* | output |
* | --- |
* | "The tray hasn't answered. Close this and try again." |
*
* @param {Sign_In_No_AnswerInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_no_answer = /** @type {((inputs?: Sign_In_No_AnswerInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_No_AnswerInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_no_answer(inputs)
	if (locale === "ko") return __ko.sign_in_no_answer(inputs)
	if (locale === "es") return __es.sign_in_no_answer(inputs)
	return __en.sign_in_no_answer(inputs)
});
/**
* | output |
* | --- |
* | "Open page" |
*
* @param {Sign_In_Open_PageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_open_page = /** @type {((inputs?: Sign_In_Open_PageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Open_PageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_open_page(inputs)
	if (locale === "ko") return __ko.sign_in_open_page(inputs)
	if (locale === "es") return __es.sign_in_open_page(inputs)
	return __en.sign_in_open_page(inputs)
});
/**
* | output |
* | --- |
* | "Sign in with your {account} account to track usage." |
*
* @param {Sign_In_To_Track_UsageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_to_track_usage = /** @type {((inputs: Sign_In_To_Track_UsageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_To_Track_UsageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_to_track_usage(inputs)
	if (locale === "ko") return __ko.sign_in_to_track_usage(inputs)
	if (locale === "es") return __es.sign_in_to_track_usage(inputs)
	return __en.sign_in_to_track_usage(inputs)
});
/**
* | output |
* | --- |
* | "Try again" |
*
* @param {Sign_In_Try_AgainInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_try_again = /** @type {((inputs?: Sign_In_Try_AgainInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Try_AgainInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_try_again(inputs)
	if (locale === "ko") return __ko.sign_in_try_again(inputs)
	if (locale === "es") return __es.sign_in_try_again(inputs)
	return __en.sign_in_try_again(inputs)
});
/**
* | output |
* | --- |
* | "Use the terminal" |
*
* @param {Sign_In_Use_TerminalInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_use_terminal = /** @type {((inputs?: Sign_In_Use_TerminalInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_Use_TerminalInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_use_terminal(inputs)
	if (locale === "ko") return __ko.sign_in_use_terminal(inputs)
	if (locale === "es") return __es.sign_in_use_terminal(inputs)
	return __en.sign_in_use_terminal(inputs)
});
/**
* | output |
* | --- |
* | "Waiting for you to approve it in the browser…" |
*
* @param {Sign_In_WaitingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_waiting = /** @type {((inputs?: Sign_In_WaitingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_WaitingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_waiting(inputs)
	if (locale === "ko") return __ko.sign_in_waiting(inputs)
	if (locale === "es") return __es.sign_in_waiting(inputs)
	return __en.sign_in_waiting(inputs)
});
/**
* | output |
* | --- |
* | "With your {account} account" |
*
* @param {Sign_In_With_AccountInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const sign_in_with_account = /** @type {((inputs: Sign_In_With_AccountInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Sign_In_With_AccountInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.sign_in_with_account(inputs)
	if (locale === "ko") return __ko.sign_in_with_account(inputs)
	if (locale === "es") return __es.sign_in_with_account(inputs)
	return __en.sign_in_with_account(inputs)
});
/**
* | output |
* | --- |
* | "Source Code" |
*
* @param {Source_CodeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const source_code = /** @type {((inputs?: Source_CodeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Source_CodeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.source_code(inputs)
	if (locale === "ko") return __ko.source_code(inputs)
	if (locale === "es") return __es.source_code(inputs)
	return __en.source_code(inputs)
});
/**
* | output |
* | --- |
* | "Source on GitHub" |
*
* @param {Source_On_GithubInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const source_on_github = /** @type {((inputs?: Source_On_GithubInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Source_On_GithubInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.source_on_github(inputs)
	if (locale === "ko") return __ko.source_on_github(inputs)
	if (locale === "es") return __es.source_on_github(inputs)
	return __en.source_on_github(inputs)
});
/**
* | output |
* | --- |
* | "stale" |
*
* @param {StaleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const stale = /** @type {((inputs?: StaleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<StaleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.stale(inputs)
	if (locale === "ko") return __ko.stale(inputs)
	if (locale === "es") return __es.stale(inputs)
	return __en.stale(inputs)
});
/**
* | output |
* | --- |
* | "Star" |
*
* @param {StarInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const star = /** @type {((inputs?: StarInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<StarInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.star(inputs)
	if (locale === "ko") return __ko.star(inputs)
	if (locale === "es") return __es.star(inputs)
	return __en.star(inputs)
});
/**
* | output |
* | --- |
* | "Star for menu bar" |
*
* @param {Star_For_Menu_BarInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const star_for_menu_bar = /** @type {((inputs?: Star_For_Menu_BarInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Star_For_Menu_BarInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.star_for_menu_bar(inputs)
	if (locale === "ko") return __ko.star_for_menu_bar(inputs)
	if (locale === "es") return __es.star_for_menu_bar(inputs)
	return __en.star_for_menu_bar(inputs)
});
/**
* | output |
* | --- |
* | "Start at Login" |
*
* @param {Start_At_LoginInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const start_at_login = /** @type {((inputs?: Start_At_LoginInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Start_At_LoginInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.start_at_login(inputs)
	if (locale === "ko") return __ko.start_at_login(inputs)
	if (locale === "es") return __es.start_at_login(inputs)
	return __en.start_at_login(inputs)
});
/**
* | output |
* | --- |
* | "Startup, appearance and more" |
*
* @param {Startup_Appearance_And_MoreInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const startup_appearance_and_more = /** @type {((inputs?: Startup_Appearance_And_MoreInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Startup_Appearance_And_MoreInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.startup_appearance_and_more(inputs)
	if (locale === "ko") return __ko.startup_appearance_and_more(inputs)
	if (locale === "es") return __es.startup_appearance_and_more(inputs)
	return __en.startup_appearance_and_more(inputs)
});
/**
* | output |
* | --- |
* | "Status" |
*
* @param {StatusInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const status = /** @type {((inputs?: StatusInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<StatusInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.status(inputs)
	if (locale === "ko") return __ko.status(inputs)
	if (locale === "es") return __es.status(inputs)
	return __en.status(inputs)
});
/**
* | output |
* | --- |
* | "Switch to {style}" |
*
* @param {Switch_To_StyleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const switch_to_style = /** @type {((inputs: Switch_To_StyleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Switch_To_StyleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.switch_to_style(inputs)
	if (locale === "ko") return __ko.switch_to_style(inputs)
	if (locale === "es") return __es.switch_to_style(inputs)
	return __en.switch_to_style(inputs)
});
/**
* | output |
* | --- |
* | "System" |
*
* @param {SystemInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const system = /** @type {((inputs?: SystemInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<SystemInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.system(inputs)
	if (locale === "ko") return __ko.system(inputs)
	if (locale === "es") return __es.system(inputs)
	return __en.system(inputs)
});
/**
* | output |
* | --- |
* | "Theme" |
*
* @param {ThemeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const theme = /** @type {((inputs?: ThemeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<ThemeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.theme(inputs)
	if (locale === "ko") return __ko.theme(inputs)
	if (locale === "es") return __es.theme(inputs)
	return __en.theme(inputs)
});
/**
* | output |
* | --- |
* | "This build" |
*
* @param {This_BuildInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const this_build = /** @type {((inputs?: This_BuildInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<This_BuildInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.this_build(inputs)
	if (locale === "ko") return __ko.this_build(inputs)
	if (locale === "es") return __es.this_build(inputs)
	return __en.this_build(inputs)
});
/**
* | output |
* | --- |
* | "Tier" |
*
* @param {TierInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const tier = /** @type {((inputs?: TierInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<TierInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.tier(inputs)
	if (locale === "ko") return __ko.tier(inputs)
	if (locale === "es") return __es.tier(inputs)
	return __en.tier(inputs)
});
/**
* | output |
* | --- |
* | "Time Format" |
*
* @param {Time_FormatInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const time_format = /** @type {((inputs?: Time_FormatInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Time_FormatInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.time_format(inputs)
	if (locale === "ko") return __ko.time_format(inputs)
	if (locale === "es") return __es.time_format(inputs)
	return __en.time_format(inputs)
});
/**
* | output |
* | --- |
* | "Auto follows the system clock. 12-hour and 24-hour pin exact reset times." |
*
* @param {Time_Format_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const time_format_hint = /** @type {((inputs?: Time_Format_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Time_Format_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.time_format_hint(inputs)
	if (locale === "ko") return __ko.time_format_hint(inputs)
	if (locale === "es") return __es.time_format_hint(inputs)
	return __en.time_format_hint(inputs)
});
/**
* | output |
* | --- |
* | "today at {time}" |
*
* @param {Today_AtInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const today_at = /** @type {((inputs: Today_AtInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Today_AtInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.today_at(inputs)
	if (locale === "ko") return __ko.today_at(inputs)
	if (locale === "es") return __es.today_at(inputs)
	return __en.today_at(inputs)
});
/**
* | output |
* | --- |
* | "tomorrow at {time}" |
*
* @param {Tomorrow_AtInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const tomorrow_at = /** @type {((inputs: Tomorrow_AtInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Tomorrow_AtInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.tomorrow_at(inputs)
	if (locale === "ko") return __ko.tomorrow_at(inputs)
	if (locale === "es") return __es.tomorrow_at(inputs)
	return __en.tomorrow_at(inputs)
});
/**
* | output |
* | --- |
* | "Too many requests" |
*
* @param {Too_Many_RequestsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const too_many_requests = /** @type {((inputs?: Too_Many_RequestsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Too_Many_RequestsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.too_many_requests(inputs)
	if (locale === "ko") return __ko.too_many_requests(inputs)
	if (locale === "es") return __es.too_many_requests(inputs)
	return __en.too_many_requests(inputs)
});
/**
* | output |
* | --- |
* | "Try Again" |
*
* @param {Try_AgainInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const try_again = /** @type {((inputs?: Try_AgainInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Try_AgainInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.try_again(inputs)
	if (locale === "ko") return __ko.try_again(inputs)
	if (locale === "es") return __es.try_again(inputs)
	return __en.try_again(inputs)
});
/**
* | output |
* | --- |
* | "Try again" |
*
* @param {Try_Again_LowercaseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const try_again_lowercase = /** @type {((inputs?: Try_Again_LowercaseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Try_Again_LowercaseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.try_again_lowercase(inputs)
	if (locale === "ko") return __ko.try_again_lowercase(inputs)
	if (locale === "es") return __es.try_again_lowercase(inputs)
	return __en.try_again_lowercase(inputs)
});
/**
* | output |
* | --- |
* | "Try Refresh in a bit." |
*
* @param {Try_Refresh_In_A_BitInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const try_refresh_in_a_bit = /** @type {((inputs?: Try_Refresh_In_A_BitInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Try_Refresh_In_A_BitInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.try_refresh_in_a_bit(inputs)
	if (locale === "ko") return __ko.try_refresh_in_a_bit(inputs)
	if (locale === "es") return __es.try_refresh_in_a_bit(inputs)
	return __en.try_refresh_in_a_bit(inputs)
});
/**
* | output |
* | --- |
* | "Try Refresh in a minute." |
*
* @param {Try_Refresh_In_A_MinuteInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const try_refresh_in_a_minute = /** @type {((inputs?: Try_Refresh_In_A_MinuteInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Try_Refresh_In_A_MinuteInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.try_refresh_in_a_minute(inputs)
	if (locale === "ko") return __ko.try_refresh_in_a_minute(inputs)
	if (locale === "es") return __es.try_refresh_in_a_minute(inputs)
	return __en.try_refresh_in_a_minute(inputs)
});
/**
* | output |
* | --- |
* | "Turn on a provider in Customize." |
*
* @param {Turn_On_A_Provider_In_CustomizeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const turn_on_a_provider_in_customize = /** @type {((inputs?: Turn_On_A_Provider_In_CustomizeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Turn_On_A_Provider_In_CustomizeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.turn_on_a_provider_in_customize(inputs)
	if (locale === "ko") return __ko.turn_on_a_provider_in_customize(inputs)
	if (locale === "es") return __es.turn_on_a_provider_in_customize(inputs)
	return __en.turn_on_a_provider_in_customize(inputs)
});
/**
* | output |
* | --- |
* | "Turn one on in Customize." |
*
* @param {Turn_One_On_In_CustomizeInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const turn_one_on_in_customize = /** @type {((inputs?: Turn_One_On_In_CustomizeInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Turn_One_On_In_CustomizeInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.turn_one_on_in_customize(inputs)
	if (locale === "ko") return __ko.turn_one_on_in_customize(inputs)
	if (locale === "es") return __es.turn_one_on_in_customize(inputs)
	return __en.turn_one_on_in_customize(inputs)
});
/**
* | output |
* | --- |
* | "Unavailable" |
*
* @param {UnavailableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const unavailable = /** @type {((inputs?: UnavailableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<UnavailableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.unavailable(inputs)
	if (locale === "ko") return __ko.unavailable(inputs)
	if (locale === "es") return __es.unavailable(inputs)
	return __en.unavailable(inputs)
});
/**
* | output |
* | --- |
* | "Unstar" |
*
* @param {UnstarInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const unstar = /** @type {((inputs?: UnstarInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<UnstarInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.unstar(inputs)
	if (locale === "ko") return __ko.unstar(inputs)
	if (locale === "es") return __es.unstar(inputs)
	return __en.unstar(inputs)
});
/**
* | output |
* | --- |
* | "Unstar from menu bar" |
*
* @param {Unstar_From_Menu_BarInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const unstar_from_menu_bar = /** @type {((inputs?: Unstar_From_Menu_BarInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Unstar_From_Menu_BarInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.unstar_from_menu_bar(inputs)
	if (locale === "ko") return __ko.unstar_from_menu_bar(inputs)
	if (locale === "es") return __es.unstar_from_menu_bar(inputs)
	return __en.unstar_from_menu_bar(inputs)
});
/**
* | output |
* | --- |
* | "Up to 2 stars per provider" |
*
* @param {Up_To_2_Stars_Per_ProviderInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const up_to_2_stars_per_provider = /** @type {((inputs?: Up_To_2_Stars_Per_ProviderInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Up_To_2_Stars_Per_ProviderInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.up_to_2_stars_per_provider(inputs)
	if (locale === "ko") return __ko.up_to_2_stars_per_provider(inputs)
	if (locale === "es") return __es.up_to_2_stars_per_provider(inputs)
	return __en.up_to_2_stars_per_provider(inputs)
});
/**
* | output |
* | --- |
* | "Up to date · checked {ago}" |
*
* @param {Up_To_Date_CheckedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const up_to_date_checked = /** @type {((inputs: Up_To_Date_CheckedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Up_To_Date_CheckedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.up_to_date_checked(inputs)
	if (locale === "ko") return __ko.up_to_date_checked(inputs)
	if (locale === "es") return __es.up_to_date_checked(inputs)
	return __en.up_to_date_checked(inputs)
});
/**
* | output |
* | --- |
* | "Update" |
*
* @param {UpdateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update = /** @type {((inputs?: UpdateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<UpdateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update(inputs)
	if (locale === "ko") return __ko.update(inputs)
	if (locale === "es") return __es.update(inputs)
	return __en.update(inputs)
});
/**
* | output |
* | --- |
* | "Update available" |
*
* @param {Update_AvailableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update_available = /** @type {((inputs?: Update_AvailableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Update_AvailableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update_available(inputs)
	if (locale === "ko") return __ko.update_available(inputs)
	if (locale === "es") return __es.update_available(inputs)
	return __en.update_available(inputs)
});
/**
* | output |
* | --- |
* | "{version} available" |
*
* @param {Update_Available_StatusInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update_available_status = /** @type {((inputs: Update_Available_StatusInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Update_Available_StatusInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update_available_status(inputs)
	if (locale === "ko") return __ko.update_available_status(inputs)
	if (locale === "es") return __es.update_available_status(inputs)
	return __en.update_available_status(inputs)
});
/**
* | output |
* | --- |
* | "Update Available" |
*
* @param {Update_Available_TitleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update_available_title = /** @type {((inputs?: Update_Available_TitleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Update_Available_TitleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update_available_title(inputs)
	if (locale === "ko") return __ko.update_available_title(inputs)
	if (locale === "es") return __es.update_available_title(inputs)
	return __en.update_available_title(inputs)
});
/**
* | output |
* | --- |
* | "AI Usage {version} is out. It can't install itself here, so get it from the release page." |
*
* @param {Update_Available_UninstallableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update_available_uninstallable = /** @type {((inputs: Update_Available_UninstallableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Update_Available_UninstallableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update_available_uninstallable(inputs)
	if (locale === "ko") return __ko.update_available_uninstallable(inputs)
	if (locale === "es") return __es.update_available_uninstallable(inputs)
	return __en.update_available_uninstallable(inputs)
});
/**
* | output |
* | --- |
* | "The update check did not answer. Check your connection and try again." |
*
* @param {Update_Check_No_AnswerInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update_check_no_answer = /** @type {((inputs?: Update_Check_No_AnswerInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Update_Check_No_AnswerInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update_check_no_answer(inputs)
	if (locale === "ko") return __ko.update_check_no_answer(inputs)
	if (locale === "es") return __es.update_check_no_answer(inputs)
	return __en.update_check_no_answer(inputs)
});
/**
* | output |
* | --- |
* | "{what}: {error}" |
*
* @param {Update_Failed_With_ErrorInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update_failed_with_error = /** @type {((inputs: Update_Failed_With_ErrorInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Update_Failed_With_ErrorInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update_failed_with_error(inputs)
	if (locale === "ko") return __ko.update_failed_with_error(inputs)
	if (locale === "es") return __es.update_failed_with_error(inputs)
	return __en.update_failed_with_error(inputs)
});
/**
* | output |
* | --- |
* | "update" |
*
* @param {Update_WordInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const update_word = /** @type {((inputs?: Update_WordInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Update_WordInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.update_word(inputs)
	if (locale === "ko") return __ko.update_word(inputs)
	if (locale === "es") return __es.update_word(inputs)
	return __en.update_word(inputs)
});
/**
* | output |
* | --- |
* | "Updated just now" |
*
* @param {Updated_Just_NowInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const updated_just_now = /** @type {((inputs?: Updated_Just_NowInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Updated_Just_NowInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.updated_just_now(inputs)
	if (locale === "ko") return __ko.updated_just_now(inputs)
	if (locale === "es") return __es.updated_just_now(inputs)
	return __en.updated_just_now(inputs)
});
/**
* | output |
* | --- |
* | "Updated {minutes}m ago" |
*
* @param {Updated_Minutes_AgoInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const updated_minutes_ago = /** @type {((inputs: Updated_Minutes_AgoInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Updated_Minutes_AgoInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.updated_minutes_ago(inputs)
	if (locale === "ko") return __ko.updated_minutes_ago(inputs)
	if (locale === "es") return __es.updated_minutes_ago(inputs)
	return __en.updated_minutes_ago(inputs)
});
/**
* | output |
* | --- |
* | "Updates" |
*
* @param {UpdatesInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const updates = /** @type {((inputs?: UpdatesInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<UpdatesInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.updates(inputs)
	if (locale === "ko") return __ko.updates(inputs)
	if (locale === "es") return __es.updates(inputs)
	return __en.updates(inputs)
});
/**
* | output |
* | --- |
* | "Automatic installs a release when it is found. Notify shows a banner. Off stops the hourly check." |
*
* @param {Updates_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const updates_hint = /** @type {((inputs?: Updates_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Updates_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.updates_hint(inputs)
	if (locale === "ko") return __ko.updates_hint(inputs)
	if (locale === "es") return __es.updates_hint(inputs)
	return __en.updates_hint(inputs)
});
/**
* | output |
* | --- |
* | "Updating…" |
*
* @param {UpdatingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const updating = /** @type {((inputs?: UpdatingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<UpdatingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.updating(inputs)
	if (locale === "ko") return __ko.updating(inputs)
	if (locale === "es") return __es.updating(inputs)
	return __en.updating(inputs)
});
/**
* | output |
* | --- |
* | "Usage" |
*
* @param {UsageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage = /** @type {((inputs?: UsageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<UsageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage(inputs)
	if (locale === "ko") return __ko.usage(inputs)
	if (locale === "es") return __es.usage(inputs)
	return __en.usage(inputs)
});
/**
* | output |
* | --- |
* | "USAGE & BALANCE" |
*
* @param {Usage_And_Balance_HeadingInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_and_balance_heading = /** @type {((inputs?: Usage_And_Balance_HeadingInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_And_Balance_HeadingInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_and_balance_heading(inputs)
	if (locale === "ko") return __ko.usage_and_balance_heading(inputs)
	if (locale === "es") return __es.usage_and_balance_heading(inputs)
	return __en.usage_and_balance_heading(inputs)
});
/**
* | output |
* | --- |
* | "Usage and balance" |
*
* @param {Usage_And_Balance_SubtitleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_and_balance_subtitle = /** @type {((inputs?: Usage_And_Balance_SubtitleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_And_Balance_SubtitleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_and_balance_subtitle(inputs)
	if (locale === "ko") return __ko.usage_and_balance_subtitle(inputs)
	if (locale === "es") return __es.usage_and_balance_subtitle(inputs)
	return __en.usage_and_balance_subtitle(inputs)
});
/**
* | output |
* | --- |
* | "Usage & Balance" |
*
* @param {Usage_And_Balance_TitleInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_and_balance_title = /** @type {((inputs?: Usage_And_Balance_TitleInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_And_Balance_TitleInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_and_balance_title(inputs)
	if (locale === "ko") return __ko.usage_and_balance_title(inputs)
	if (locale === "es") return __es.usage_and_balance_title(inputs)
	return __en.usage_and_balance_title(inputs)
});
/**
* | output |
* | --- |
* | "Usage by period" |
*
* @param {Usage_By_PeriodInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_by_period = /** @type {((inputs?: Usage_By_PeriodInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_By_PeriodInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_by_period(inputs)
	if (locale === "ko") return __ko.usage_by_period(inputs)
	if (locale === "es") return __es.usage_by_period(inputs)
	return __en.usage_by_period(inputs)
});
/**
* | output |
* | --- |
* | "Usage Display" |
*
* @param {Usage_DisplayInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_display = /** @type {((inputs?: Usage_DisplayInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_DisplayInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_display(inputs)
	if (locale === "ko") return __ko.usage_display(inputs)
	if (locale === "es") return __es.usage_display(inputs)
	return __en.usage_display(inputs)
});
/**
* | output |
* | --- |
* | "Usage goal" |
*
* @param {Usage_GoalInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_goal = /** @type {((inputs?: Usage_GoalInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_GoalInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_goal(inputs)
	if (locale === "ko") return __ko.usage_goal(inputs)
	if (locale === "es") return __es.usage_goal(inputs)
	return __en.usage_goal(inputs)
});
/**
* | output |
* | --- |
* | "Show a goal based on time elapsed in each usage window. Monthly goals may be estimated." |
*
* @param {Usage_Goal_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_goal_hint = /** @type {((inputs?: Usage_Goal_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_Goal_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_goal_hint(inputs)
	if (locale === "ko") return __ko.usage_goal_hint(inputs)
	if (locale === "es") return __es.usage_goal_hint(inputs)
	return __en.usage_goal_hint(inputs)
});
/**
* | output |
* | --- |
* | "Usage unavailable" |
*
* @param {Usage_UnavailableInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const usage_unavailable = /** @type {((inputs?: Usage_UnavailableInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Usage_UnavailableInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.usage_unavailable(inputs)
	if (locale === "ko") return __ko.usage_unavailable(inputs)
	if (locale === "es") return __es.usage_unavailable(inputs)
	return __en.usage_unavailable(inputs)
});
/**
* | output |
* | --- |
* | "Used" |
*
* @param {UsedInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const used = /** @type {((inputs?: UsedInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<UsedInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.used(inputs)
	if (locale === "ko") return __ko.used(inputs)
	if (locale === "es") return __es.used(inputs)
	return __en.used(inputs)
});
/**
* | output |
* | --- |
* | "used" |
*
* @param {Used_LowercaseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const used_lowercase = /** @type {((inputs?: Used_LowercaseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Used_LowercaseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.used_lowercase(inputs)
	if (locale === "ko") return __ko.used_lowercase(inputs)
	if (locale === "es") return __es.used_lowercase(inputs)
	return __en.used_lowercase(inputs)
});
/**
* | output |
* | --- |
* | "Version" |
*
* @param {VersionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const version = /** @type {((inputs?: VersionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<VersionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.version(inputs)
	if (locale === "ko") return __ko.version(inputs)
	if (locale === "es") return __es.version(inputs)
	return __en.version(inputs)
});
/**
* | output |
* | --- |
* | "View release" |
*
* @param {View_ReleaseInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const view_release = /** @type {((inputs?: View_ReleaseInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<View_ReleaseInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.view_release(inputs)
	if (locale === "ko") return __ko.view_release(inputs)
	if (locale === "es") return __es.view_release(inputs)
	return __en.view_release(inputs)
});
/**
* | output |
* | --- |
* | "View Release" |
*
* @param {View_Release_ActionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const view_release_action = /** @type {((inputs?: View_Release_ActionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<View_Release_ActionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.view_release_action(inputs)
	if (locale === "ko") return __ko.view_release_action(inputs)
	if (locale === "es") return __es.view_release_action(inputs)
	return __en.view_release_action(inputs)
});
/**
* | output |
* | --- |
* | "Waiting for update" |
*
* @param {Waiting_For_UpdateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const waiting_for_update = /** @type {((inputs?: Waiting_For_UpdateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Waiting_For_UpdateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.waiting_for_update(inputs)
	if (locale === "ko") return __ko.waiting_for_update(inputs)
	if (locale === "es") return __es.waiting_for_update(inputs)
	return __en.waiting_for_update(inputs)
});
/**
* | output |
* | --- |
* | "Weekly" |
*
* @param {WeeklyInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const weekly = /** @type {((inputs?: WeeklyInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<WeeklyInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.weekly(inputs)
	if (locale === "ko") return __ko.weekly(inputs)
	if (locale === "es") return __es.weekly(inputs)
	return __en.weekly(inputs)
});
/**
* | output |
* | --- |
* | "We turned on the providers that have credentials on this PC. Add or hide providers any time." |
*
* @param {Welcome_HintInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const welcome_hint = /** @type {((inputs?: Welcome_HintInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Welcome_HintInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.welcome_hint(inputs)
	if (locale === "ko") return __ko.welcome_hint(inputs)
	if (locale === "es") return __es.welcome_hint(inputs)
	return __en.welcome_hint(inputs)
});
/**
* | output |
* | --- |
* | "Welcome to AI Usage" |
*
* @param {Welcome_To_Ai_UsageInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const welcome_to_ai_usage = /** @type {((inputs?: Welcome_To_Ai_UsageInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Welcome_To_Ai_UsageInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.welcome_to_ai_usage(inputs)
	if (locale === "ko") return __ko.welcome_to_ai_usage(inputs)
	if (locale === "es") return __es.welcome_to_ai_usage(inputs)
	return __en.welcome_to_ai_usage(inputs)
});
/**
* | output |
* | --- |
* | "What changed in each version" |
*
* @param {What_Changed_Each_VersionInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const what_changed_each_version = /** @type {((inputs?: What_Changed_Each_VersionInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<What_Changed_Each_VersionInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.what_changed_each_version(inputs)
	if (locale === "ko") return __ko.what_changed_each_version(inputs)
	if (locale === "es") return __es.what_changed_each_version(inputs)
	return __en.what_changed_each_version(inputs)
});
/**
* | output |
* | --- |
* | "You have no rate limit resets" |
*
* @param {You_Have_No_Rate_Limit_ResetsInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const you_have_no_rate_limit_resets = /** @type {((inputs?: You_Have_No_Rate_Limit_ResetsInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<You_Have_No_Rate_Limit_ResetsInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.you_have_no_rate_limit_resets(inputs)
	if (locale === "ko") return __ko.you_have_no_rate_limit_resets(inputs)
	if (locale === "es") return __es.you_have_no_rate_limit_resets(inputs)
	return __en.you_have_no_rate_limit_resets(inputs)
});
/**
* | output |
* | --- |
* | "You're Up to Date" |
*
* @param {Youre_Up_To_DateInputs} inputs
* @param {{ locale?: "en" | "pt-BR" | "ko" | "es" }} options
* @returns {LocalizedString}
*/
export const youre_up_to_date = /** @type {((inputs?: Youre_Up_To_DateInputs, options?: { locale?: "en" | "pt-BR" | "ko" | "es" }) => LocalizedString) & import('../runtime.js').MessageMetadata<Youre_Up_To_DateInputs, { locale?: "en" | "pt-BR" | "ko" | "es" }, {}>} */ ((inputs = {}, options = {}) => {
	const locale = experimentalStaticLocale ?? options.locale ?? getLocale()
	if (locale === "pt-BR") return __pt_br2.youre_up_to_date(inputs)
	if (locale === "ko") return __ko.youre_up_to_date(inputs)
	if (locale === "es") return __es.youre_up_to_date(inputs)
	return __en.youre_up_to_date(inputs)
});