//! Trilingual localization table (`en`, `zh-Hans`, `zh-Hant`) with automated key parity.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum AppLanguage {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "en")]
    En,
    #[serde(rename = "zh-Hans")]
    ZhHans,
    #[serde(rename = "zh-Hant")]
    ZhHant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedLocale {
    En,
    ZhHans,
    ZhHant,
}

impl ResolvedLocale {
    pub fn tag(self) -> &'static str {
        match self {
            ResolvedLocale::En => "en",
            ResolvedLocale::ZhHans => "zh-Hans",
            ResolvedLocale::ZhHant => "zh-Hant",
        }
    }
}

impl AppLanguage {
    pub const ALL: [AppLanguage; 4] = [
        AppLanguage::System,
        AppLanguage::En,
        AppLanguage::ZhHans,
        AppLanguage::ZhHant,
    ];

    pub fn from_wire(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "en" => AppLanguage::En,
            "zh-hans" | "zh-cn" | "zh-sg" => AppLanguage::ZhHans,
            "zh-hant" | "zh-tw" | "zh-hk" | "zh-mo" => AppLanguage::ZhHant,
            _ => AppLanguage::System,
        }
    }

    pub fn to_wire(self) -> &'static str {
        match self {
            AppLanguage::System => "system",
            AppLanguage::En => "en",
            AppLanguage::ZhHans => "zh-Hans",
            AppLanguage::ZhHant => "zh-Hant",
        }
    }

    pub fn resolve(self) -> ResolvedLocale {
        let env_lang = std::env::var("LC_ALL")
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("LC_MESSAGES").ok().filter(|s| !s.is_empty()))
            .or_else(|| std::env::var("LANG").ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "en".into());
        self.resolve_with_tag(&env_lang)
    }

    pub fn resolve_with_tag(self, system_tag: &str) -> ResolvedLocale {
        match self {
            AppLanguage::En => ResolvedLocale::En,
            AppLanguage::ZhHans => ResolvedLocale::ZhHans,
            AppLanguage::ZhHant => ResolvedLocale::ZhHant,
            AppLanguage::System => resolve_system(system_tag),
        }
    }

    pub fn native_label(self, resolved: ResolvedLocale) -> &'static str {
        match self {
            AppLanguage::System => L10n::new(resolved).text(L10nKey::LangFollowSystem),
            AppLanguage::En => "English",
            AppLanguage::ZhHans => "简体中文",
            AppLanguage::ZhHant => "繁體中文",
        }
    }
}

pub fn resolve_system(raw: &str) -> ResolvedLocale {
    let s = raw
        .trim()
        .to_ascii_lowercase()
        .split('.')
        .next()
        .unwrap_or("en")
        .replace('_', "-");
    if s.starts_with("zh-hant")
        || s.starts_with("zh-tw")
        || s.starts_with("zh-hk")
        || s.starts_with("zh-mo")
    {
        ResolvedLocale::ZhHant
    } else if s.starts_with("zh") {
        ResolvedLocale::ZhHans
    } else {
        ResolvedLocale::En
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum L10nKey {
    Connect, Disconnect, Connected, Disconnected, Connecting, Offline, Protected, WaitingForService,
    ClickToConnect, Retry, Cancel, Add, Done, RemoveEllipsis, Remove, Enable, Off, Timeout, Unknown, Unlimited,
    OpenWindow, OpenMainWindow, Settings, SettingsEllipsis, QuitChaka, MenuConnection, MenuSmartMode,
    MenuGlobalMode, MenuRefreshUsage, MenuLanguage,
    StartingChaka, CouldNotReachService,
    RefreshUsage, MonthlyQuotaUsed, ThisMonth, ExpiresPrefix, PeakPrefix, NoUsageYet, NoData, NoRecentUsage,
    Tailnet, TailnetNoneConnected, AddTailnetProfileHelp, AddTailnetTitle, TailnetOAuthSubtitle, SystemTailscale,
    TailnetNeedsAuthHelp, AuthorizeInBrowser, CopyIpFormat, RemoveTailnetConfirmTitle, RemoveTailnetConfirmBody,
    FieldName, FieldNameOptionalPlaceholder, FieldHostname, FieldHostnamePlaceholder, FieldAuthKey,
    FieldAuthKeyPlaceholder, FieldExitNode, FieldExitNodePlaceholder, AcceptSubnetRoutes, AdvancedOptions,
    SignInWithTailscale, WaitingForTailscaleSignIn, WaitingForTailscaleSignInBody, OpenBrowser, CopyLink,
    Copied, CancelSignIn, TailnetNameRequiredForKey,
    Lines, Ping, PingHelp, NoLinesAvailable, RefreshToSyncLines, EnhancedEncryption, Encrypted, CopyLineName,
    DismissError, Smart, Global, SmartModeHelp, GlobalModeHelp, SystemProxy, Tun, TunSwitchToSystemHelp,
    TunSwitchToTunHelp, TunEnableAdminHelp, TunModeActiveA11y, SystemModeActiveA11y,
    SignInSubtitle, SignInFieldLabel, SignInPlaceholder, Paste, ContinueAction, SignInInviteHint,
    Language, LangFollowSystem, ConnectionCheck, Check, CheckFailed, Direct, CopyIp, AllAppRouting, Active,
    NeedsAdminApproval, Account, SignedOut, SignOutEllipsis, SignOut, Service, Details, Core, Mode, ProtocolLabel,
    SignOutConfirmTitle, SignOutConfirmBody, RemoveTunConfirmTitle, RemoveTunConfirmBody,
    SoftwareUpdate, UpdateAvailableTitle, UpdateRequiredTitle, UpdateRequiredBody, DownloadUpdate, Dismiss,
    CheckForUpdates, Checking, UpToDate, UpdateAvailableBadge, UpdateRequiredBadge, UpdateNotConfigured,
    AutoCheckUpdates, AutoInstallUpdates, AutoInstallUpdatesSubtitle, UpdateNow, RestartToUpdate,
    DownloadingUpdate, VerifyingUpdate, InstallingUpdate, UpdateReadyToRestart,
    LaunchAtLogin, LaunchAtLoginSubtitle, SilentLaunch, SilentLaunchSubtitle,
    AutoSync, SyncEveryHours, SyncEveryMinutes,
    SettingsTabGeneral, SettingsTabNetwork, SettingsTabUpdates, SettingsTabAccount,
    ManageTailnets, TailnetEmptySettings, ReleaseNotes, CopyInfo, OpenSignIn, SignedOutSettingsPrompt,
    AppVersionLabel, ClearInput, AppearanceSection, StartupSection,
    AnnouncementDefaultTitle, GotIt, OpenInBrowser, ReloadPage, FailedToLoadPage,
    HelperOutdatedBanner, HelperLegacyBanner, HelperIncompatibleBanner, UpdateService,
    HelperUpdateAvailable, HelperUpgradeNeeded, HelperCoreLabel,
    DebugConsoleTitle, DebugLive, DebugPaused, DebugPause, DebugResume, DebugClear,
    DebugCopyLogs, DebugCopied, DebugSearchPlaceholder, DebugAllLevels, DebugAllSources,
    DebugLogLevel, DebugNoLogs,
    RegionUSDirect, RegionJPDirect, RegionJPResidential, RegionCFRelay, RegionOther,
    TagRelay, TagResidential,
}

#[derive(Debug, Clone, Copy)]
pub struct L10n {
    pub locale: ResolvedLocale,
}

impl L10n {
    pub fn new(locale: ResolvedLocale) -> Self {
        Self { locale }
    }

    pub fn text(self, key: L10nKey) -> &'static str {
        match self.locale {
            ResolvedLocale::En => en(key),
            ResolvedLocale::ZhHans => zh_hans(key),
            ResolvedLocale::ZhHant => zh_hant(key),
        }
    }

    pub fn format(self, key: L10nKey, args: &[&str]) -> String {
        let mut out = self.text(key).to_string();
        for arg in args {
            if let Some(idx) = out.find("{0}") {
                out.replace_range(idx..idx + 3, arg);
            } else if let Some(idx) = out.find("%@") {
                out.replace_range(idx..idx + 2, arg);
            }
        }
        out
    }

    pub fn group_label<'a>(self, id: &str, fallback: &'a str) -> &'a str {
        match id {
            "us_direct" => self.text(L10nKey::RegionUSDirect),
            "jp_direct" => self.text(L10nKey::RegionJPDirect),
            "jp_residential" => self.text(L10nKey::RegionJPResidential),
            "cf_relay" => self.text(L10nKey::RegionCFRelay),
            "other" => self.text(L10nKey::RegionOther),
            _ => fallback,
        }
    }

    pub fn compact_tag(self, raw: Option<&str>) -> Option<&str> {
        match raw?.to_ascii_lowercase().as_str() {
            "relay" => Some(self.text(L10nKey::TagRelay)),
            "residential" => Some(self.text(L10nKey::TagResidential)),
            _ => raw,
        }
    }
}

fn en(key: L10nKey) -> &'static str {
    use L10nKey::*;
    match key {
        Connect => "Connect",
        Disconnect => "Disconnect",
        Connected => "Connected",
        Disconnected => "Disconnected",
        Connecting => "Connecting",
        Offline => "Offline",
        Protected => "Protected",
        WaitingForService => "Waiting for service",
        ClickToConnect => "Click to connect",
        Retry => "Retry",
        Cancel => "Cancel",
        Add => "Add",
        Done => "Done",
        RemoveEllipsis => "Remove...",
        Remove => "Remove",
        Enable => "Enable",
        Off => "Off",
        Timeout => "Timeout",
        Unknown => "Unknown",
        Unlimited => "Unlimited",
        OpenWindow => "Open window",
        OpenMainWindow => "Open main window",
        Settings => "Settings",
        SettingsEllipsis => "Settings...",
        QuitChaka => "Quit Chaka",
        MenuConnection => "Connection",
        MenuSmartMode => "Smart Mode",
        MenuGlobalMode => "Global Mode",
        MenuRefreshUsage => "Refresh Usage",
        MenuLanguage => "Language",
        StartingChaka => "Starting Chaka",
        CouldNotReachService => "Could not reach service",
        RefreshUsage => "Refresh usage",
        MonthlyQuotaUsed => "Monthly quota used",
        ThisMonth => "This month",
        ExpiresPrefix => "Expires %@",
        PeakPrefix => "Peak %@",
        NoUsageYet => "No usage yet",
        NoData => "No data",
        NoRecentUsage => "No recent usage",
        Tailnet => "Tailnet",
        TailnetNoneConnected => "None connected",
        AddTailnetProfileHelp => "Add a tailnet profile",
        AddTailnetTitle => "Add Tailnet",
        TailnetOAuthSubtitle => "Sign in with your official Tailscale account in the browser.",
        SystemTailscale => "System Tailscale",
        TailnetNeedsAuthHelp => "Sign-in required. Click to open browser.",
        AuthorizeInBrowser => "Authorize in Browser",
        CopyIpFormat => "Copy IP (%@)",
        RemoveTailnetConfirmTitle => "Remove \"%@\"?",
        RemoveTailnetConfirmBody => "This removes the saved tailnet configuration from Chaka.",
        FieldName => "Name",
        FieldNameOptionalPlaceholder => "Personal or Work (optional)",
        FieldHostname => "Hostname",
        FieldHostnamePlaceholder => "chaka-linux (optional)",
        FieldAuthKey => "Auth key",
        FieldAuthKeyPlaceholder => "tskey-auth-... (optional)",
        FieldExitNode => "Exit node",
        FieldExitNodePlaceholder => "IP or node name (optional)",
        AcceptSubnetRoutes => "Accept subnet routes",
        AdvancedOptions => "Advanced",
        SignInWithTailscale => "Sign in with Tailscale",
        WaitingForTailscaleSignIn => "Waiting for Tailscale sign-in...",
        WaitingForTailscaleSignInBody => "Finish signing in using your browser. Chaka will connect automatically.",
        OpenBrowser => "Open Browser",
        CopyLink => "Copy Link",
        Copied => "Copied",
        CancelSignIn => "Cancel Sign-In",
        TailnetNameRequiredForKey => "Enter a name when using an auth key.",
        Lines => "Lines",
        Ping => "Ping",
        PingHelp => "Measure latency to all lines",
        NoLinesAvailable => "No lines available",
        RefreshToSyncLines => "Refresh your account to sync available lines.",
        EnhancedEncryption => "Enhanced encryption",
        Encrypted => "Encrypted",
        CopyLineName => "Copy Line Name",
        DismissError => "Dismiss error",
        Smart => "Smart",
        Global => "Global",
        SmartModeHelp => "Route by smart rules (Ctrl+1)",
        GlobalModeHelp => "Route all traffic (Ctrl+2)",
        SystemProxy => "System",
        Tun => "TUN",
        TunSwitchToSystemHelp => "Switch to System Proxy mode",
        TunSwitchToTunHelp => "Switch to all-app routing",
        TunEnableAdminHelp => "Enable all-app routing (one-time admin approval)",
        TunModeActiveA11y => "All-app routing active",
        SystemModeActiveA11y => "System Proxy mode active",
        SignInSubtitle => "Paste your personal link to sign in",
        SignInFieldLabel => "Access link",
        SignInPlaceholder => "https://.../sub/...",
        Paste => "Paste",
        ContinueAction => "Continue",
        SignInInviteHint => "Or open your invite page for one-click sign-in.",
        Language => "Language",
        LangFollowSystem => "Follow System",
        ConnectionCheck => "Connection check",
        Check => "Check",
        CheckFailed => "Check failed",
        Direct => "Direct",
        CopyIp => "Copy IP address",
        AllAppRouting => "All-app routing",
        Active => "Active",
        NeedsAdminApproval => "Needs one-time admin approval",
        Account => "Account",
        SignedOut => "Signed out",
        SignOutEllipsis => "Sign Out...",
        SignOut => "Sign Out",
        Service => "Service",
        Details => "Details",
        Core => "Core",
        Mode => "Mode",
        ProtocolLabel => "Protocol",
        SignOutConfirmTitle => "Sign out of %@?",
        SignOutConfirmBody => "You will need your personal access pass to sign back in.",
        RemoveTunConfirmTitle => "Remove all-app routing service?",
        RemoveTunConfirmBody => "Chaka will switch back to System Proxy mode.",
        SoftwareUpdate => "Software update",
        UpdateAvailableTitle => "Update available (%@)",
        UpdateRequiredTitle => "Update required (%@+)",
        UpdateRequiredBody => "Please install the latest version to keep using Chaka.",
        DownloadUpdate => "Download",
        Dismiss => "Dismiss",
        CheckForUpdates => "Check",
        Checking => "Checking...",
        UpToDate => "Up to date",
        UpdateAvailableBadge => "%@ available",
        UpdateRequiredBadge => "Requires %@+",
        UpdateNotConfigured => "No update source configured",
        AutoCheckUpdates => "Check automatically",
        AutoInstallUpdates => "Auto-download updates",
        AutoInstallUpdatesSubtitle => "Verify and prepare updates in the background",
        UpdateNow => "Update Now",
        RestartToUpdate => "Restart to Update",
        DownloadingUpdate => "Downloading update... %@",
        VerifyingUpdate => "Verifying update...",
        InstallingUpdate => "Preparing restart...",
        UpdateReadyToRestart => "Version %@ is ready to install.",
        LaunchAtLogin => "Launch at login",
        LaunchAtLoginSubtitle => "Automatically open Chaka when you sign in to Linux",
        SilentLaunch => "Start silently",
        SilentLaunchSubtitle => "Open in the system tray without showing a window",
        AutoSync => "Auto-sync",
        SyncEveryHours => "Every %@h",
        SyncEveryMinutes => "Every %@m",
        SettingsTabGeneral => "General",
        SettingsTabNetwork => "Network",
        SettingsTabUpdates => "Updates",
        SettingsTabAccount => "Account",
        ManageTailnets => "Manage Tailnets",
        TailnetEmptySettings => "No Tailnets configured yet.",
        ReleaseNotes => "Release notes",
        CopyInfo => "Copy info",
        OpenSignIn => "Open Sign In",
        SignedOutSettingsPrompt => "Sign in with your personal access link to sync lines and usage.",
        AppVersionLabel => "App",
        ClearInput => "Clear",
        AppearanceSection => "Appearance",
        StartupSection => "Startup",
        AnnouncementDefaultTitle => "Notice",
        GotIt => "Got it",
        OpenInBrowser => "Open in Browser",
        ReloadPage => "Reload",
        FailedToLoadPage => "Unable to load page",
        HelperOutdatedBanner => "Network service update available",
        HelperLegacyBanner => "Network service needs upgrade for decoupled mode",
        HelperIncompatibleBanner => "Network service is incompatible with this version",
        UpdateService => "Update Service",
        HelperUpdateAvailable => "Update available",
        HelperUpgradeNeeded => "Upgrade needed",
        HelperCoreLabel => "Helper core %@",
        DebugConsoleTitle => "Debug Console",
        DebugLive => "Live",
        DebugPaused => "Paused",
        DebugPause => "Pause",
        DebugResume => "Resume",
        DebugClear => "Clear",
        DebugCopyLogs => "Copy",
        DebugCopied => "Copied",
        DebugSearchPlaceholder => "Filter logs…",
        DebugAllLevels => "All",
        DebugAllSources => "All sources",
        DebugLogLevel => "Core level",
        DebugNoLogs => "No log entries yet",
        RegionUSDirect => "United States",
        RegionJPDirect => "Japan",
        RegionJPResidential => "Japan Residential",
        RegionCFRelay => "CDN Relay",
        RegionOther => "Other",
        TagRelay => "Relay",
        TagResidential => "Residential",
    }
}

fn zh_hans(key: L10nKey) -> &'static str {
    use L10nKey::*;
    match key {
        Connect => "连接",
        Disconnect => "断开",
        Connected => "已连接",
        Disconnected => "未连接",
        Connecting => "正在连接",
        Offline => "离线",
        Protected => "已保护",
        WaitingForService => "正在等待服务",
        ClickToConnect => "点击连接",
        Retry => "重试",
        Cancel => "取消",
        Add => "添加",
        Done => "完成",
        RemoveEllipsis => "移除...",
        Remove => "移除",
        Enable => "启用",
        Off => "关闭",
        Timeout => "超时",
        Unknown => "未知",
        Unlimited => "不限额",
        OpenWindow => "打开窗口",
        OpenMainWindow => "打开主窗口",
        Settings => "设置",
        SettingsEllipsis => "设置...",
        QuitChaka => "退出 Chaka",
        MenuConnection => "连接",
        MenuSmartMode => "智能模式",
        MenuGlobalMode => "全局模式",
        MenuRefreshUsage => "刷新用量",
        MenuLanguage => "语言",
        StartingChaka => "正在启动 Chaka",
        CouldNotReachService => "无法连接后台服务",
        RefreshUsage => "刷新用量",
        MonthlyQuotaUsed => "本月已用流量",
        ThisMonth => "本月",
        ExpiresPrefix => "到期 %@",
        PeakPrefix => "峰值 %@",
        NoUsageYet => "暂无用量",
        NoData => "暂无数据",
        NoRecentUsage => "近期无流量",
        Tailnet => "Tailnet",
        TailnetNoneConnected => "未连接",
        AddTailnetProfileHelp => "添加 Tailnet 配置",
        AddTailnetTitle => "添加 Tailnet",
        TailnetOAuthSubtitle => "在浏览器中登录官方 Tailscale 账号。",
        SystemTailscale => "系统 Tailscale",
        TailnetNeedsAuthHelp => "需要授权登录，点击打开浏览器",
        AuthorizeInBrowser => "在浏览器中授权",
        CopyIpFormat => "复制 IP (%@)",
        RemoveTailnetConfirmTitle => "移除「%@」？",
        RemoveTailnetConfirmBody => "这将从 Chaka 中删除已保存的 Tailnet 配置。",
        FieldName => "名称",
        FieldNameOptionalPlaceholder => "个人或工作（可选）",
        FieldHostname => "主机名",
        FieldHostnamePlaceholder => "chaka-linux（可选）",
        FieldAuthKey => "授权密钥",
        FieldAuthKeyPlaceholder => "tskey-auth-...（可选）",
        FieldExitNode => "出口节点",
        FieldExitNodePlaceholder => "IP 或节点名（可选）",
        AcceptSubnetRoutes => "接收子网路由",
        AdvancedOptions => "高级选项",
        SignInWithTailscale => "使用 Tailscale 登录",
        WaitingForTailscaleSignIn => "正在等待 Tailscale 登录...",
        WaitingForTailscaleSignInBody => "请在浏览器中完成授权，Chaka 会自动连接。",
        OpenBrowser => "打开浏览器",
        CopyLink => "复制链接",
        Copied => "已复制",
        CancelSignIn => "取消登录",
        TailnetNameRequiredForKey => "使用授权密钥时请填写名称。",
        Lines => "线路",
        Ping => "测速",
        PingHelp => "测量所有线路延迟",
        NoLinesAvailable => "暂无可用线路",
        RefreshToSyncLines => "请刷新账号以同步可用线路。",
        EnhancedEncryption => "增强加密",
        Encrypted => "已加密",
        CopyLineName => "复制线路名称",
        DismissError => "关闭错误提示",
        Smart => "智能",
        Global => "全局",
        SmartModeHelp => "按规则智能分流 (Ctrl+1)",
        GlobalModeHelp => "全部流量走代理 (Ctrl+2)",
        SystemProxy => "系统",
        Tun => "TUN",
        TunSwitchToSystemHelp => "切换到系统代理模式",
        TunSwitchToTunHelp => "切换到全局应用接管",
        TunEnableAdminHelp => "启用全局应用接管（需一次管理员授权）",
        TunModeActiveA11y => "当前为全局应用接管",
        SystemModeActiveA11y => "当前为系统代理模式",
        SignInSubtitle => "粘贴你的专属链接以登录",
        SignInFieldLabel => "专属链接",
        SignInPlaceholder => "https://.../sub/...",
        Paste => "粘贴",
        ContinueAction => "继续",
        SignInInviteHint => "或在邀请页点击一键登录即可自动绑定。",
        Language => "语言",
        LangFollowSystem => "跟随系统",
        ConnectionCheck => "连通性检测",
        Check => "检测",
        CheckFailed => "检测失败",
        Direct => "直连",
        CopyIp => "复制 IP 地址",
        AllAppRouting => "全局应用接管",
        Active => "已启用",
        NeedsAdminApproval => "需要一次管理员授权",
        Account => "账号",
        SignedOut => "未登录",
        SignOutEllipsis => "退出登录...",
        SignOut => "退出登录",
        Service => "服务",
        Details => "详情",
        Core => "内核",
        Mode => "模式",
        ProtocolLabel => "协议",
        SignOutConfirmTitle => "退出账号 %@？",
        SignOutConfirmBody => "重新登录需要你的专属访问凭证。",
        RemoveTunConfirmTitle => "移除全局应用接管服务？",
        RemoveTunConfirmBody => "Chaka 将切回系统代理模式。",
        SoftwareUpdate => "软件更新",
        UpdateAvailableTitle => "发现新版本 (%@)",
        UpdateRequiredTitle => "需要更新 (%@ 及以上)",
        UpdateRequiredBody => "请更新至最新版本以继续使用 Chaka。",
        DownloadUpdate => "下载更新",
        Dismiss => "忽略",
        CheckForUpdates => "检查",
        Checking => "检查中...",
        UpToDate => "已是最新",
        UpdateAvailableBadge => "可更新至 %@",
        UpdateRequiredBadge => "最低要求 %@",
        UpdateNotConfigured => "未配置更新源",
        AutoCheckUpdates => "自动检查更新",
        AutoInstallUpdates => "自动下载更新",
        AutoInstallUpdatesSubtitle => "在后台校验并准备更新，重启即可安装",
        UpdateNow => "立即更新",
        RestartToUpdate => "重启并更新",
        DownloadingUpdate => "正在下载更新... %@",
        VerifyingUpdate => "正在校验更新...",
        InstallingUpdate => "正在准备重启...",
        UpdateReadyToRestart => "版本 %@ 已准备就绪，重启即可完成更新。",
        LaunchAtLogin => "开机自启",
        LaunchAtLoginSubtitle => "登录 Linux 桌面时自动启动 Chaka",
        SilentLaunch => "静默启动",
        SilentLaunchSubtitle => "启动时驻留系统托盘，不弹出主窗口",
        AutoSync => "定时同步",
        SyncEveryHours => "每 %@ 小时",
        SyncEveryMinutes => "每 %@ 分钟",
        SettingsTabGeneral => "通用",
        SettingsTabNetwork => "网络",
        SettingsTabUpdates => "更新",
        SettingsTabAccount => "账号",
        ManageTailnets => "管理 Tailnet",
        TailnetEmptySettings => "尚未添加任何 Tailnet。",
        ReleaseNotes => "更新说明",
        CopyInfo => "复制信息",
        OpenSignIn => "前往登录",
        SignedOutSettingsPrompt => "使用专属访问链接登录后即可同步线路与用量。",
        AppVersionLabel => "客户端",
        ClearInput => "清空",
        AppearanceSection => "外观",
        StartupSection => "启动",
        AnnouncementDefaultTitle => "公告",
        GotIt => "知道了",
        OpenInBrowser => "在浏览器中打开",
        ReloadPage => "重新加载",
        FailedToLoadPage => "页面加载失败",
        HelperOutdatedBanner => "后台网络服务有可用更新",
        HelperLegacyBanner => "后台网络服务需升级以启用解耦架构",
        HelperIncompatibleBanner => "后台网络服务与当前版本不兼容",
        UpdateService => "更新服务",
        HelperUpdateAvailable => "可更新",
        HelperUpgradeNeeded => "需要升级",
        HelperCoreLabel => "服务内核 %@",
        DebugConsoleTitle => "除错控制台",
        DebugLive => "实时",
        DebugPaused => "已暂停",
        DebugPause => "暂停",
        DebugResume => "继续",
        DebugClear => "清空",
        DebugCopyLogs => "复制",
        DebugCopied => "已复制",
        DebugSearchPlaceholder => "筛选日志…",
        DebugAllLevels => "全部",
        DebugAllSources => "全部来源",
        DebugLogLevel => "内核级别",
        DebugNoLogs => "暂无日志记录",
        RegionUSDirect => "美国",
        RegionJPDirect => "日本",
        RegionJPResidential => "日本家宽",
        RegionCFRelay => "CDN 中转",
        RegionOther => "其他",
        TagRelay => "中转",
        TagResidential => "家宽",
    }
}

fn zh_hant(key: L10nKey) -> &'static str {
    use L10nKey::*;
    match key {
        Connect => "連線",
        Disconnect => "中斷",
        Connected => "已連線",
        Disconnected => "未連線",
        Connecting => "正在連線",
        Offline => "離線",
        Protected => "已保護",
        WaitingForService => "正在等待服務",
        ClickToConnect => "點擊連線",
        Retry => "重試",
        Cancel => "取消",
        Add => "新增",
        Done => "完成",
        RemoveEllipsis => "移除...",
        Remove => "移除",
        Enable => "啟用",
        Off => "關閉",
        Timeout => "逾時",
        Unknown => "未知",
        Unlimited => "無限額",
        OpenWindow => "開啟視窗",
        OpenMainWindow => "開啟主視窗",
        Settings => "設定",
        SettingsEllipsis => "設定...",
        QuitChaka => "結束 Chaka",
        MenuConnection => "連線",
        MenuSmartMode => "智慧模式",
        MenuGlobalMode => "全域模式",
        MenuRefreshUsage => "重新整理用量",
        MenuLanguage => "語言",
        StartingChaka => "正在啟動 Chaka",
        CouldNotReachService => "無法連線後台服務",
        RefreshUsage => "重新整理用量",
        MonthlyQuotaUsed => "本月已用流量",
        ThisMonth => "本月",
        ExpiresPrefix => "到期 %@",
        PeakPrefix => "峰值 %@",
        NoUsageYet => "暫無用量",
        NoData => "暫無資料",
        NoRecentUsage => "近期無流量",
        Tailnet => "Tailnet",
        TailnetNoneConnected => "未連線",
        AddTailnetProfileHelp => "新增 Tailnet 設定",
        AddTailnetTitle => "新增 Tailnet",
        TailnetOAuthSubtitle => "在瀏覽器中登入官方 Tailscale 帳號。",
        SystemTailscale => "系統 Tailscale",
        TailnetNeedsAuthHelp => "需要授權登入，點擊開啟瀏覽器",
        AuthorizeInBrowser => "在瀏覽器中授權",
        CopyIpFormat => "複製 IP (%@)",
        RemoveTailnetConfirmTitle => "移除「%@」？",
        RemoveTailnetConfirmBody => "這將從 Chaka 中刪除已儲存的 Tailnet 設定。",
        FieldName => "名稱",
        FieldNameOptionalPlaceholder => "個人或工作（選填）",
        FieldHostname => "主機名稱",
        FieldHostnamePlaceholder => "chaka-linux（選填）",
        FieldAuthKey => "授權金鑰",
        FieldAuthKeyPlaceholder => "tskey-auth-...（選填）",
        FieldExitNode => "出口節點",
        FieldExitNodePlaceholder => "IP 或節點名稱（選填）",
        AcceptSubnetRoutes => "接受子網路路由",
        AdvancedOptions => "進階選項",
        SignInWithTailscale => "使用 Tailscale 登入",
        WaitingForTailscaleSignIn => "正在等待 Tailscale 登入...",
        WaitingForTailscaleSignInBody => "請在瀏覽器中完成授權，Chaka 會自動連線。",
        OpenBrowser => "開啟瀏覽器",
        CopyLink => "複製連結",
        Copied => "已複製",
        CancelSignIn => "取消登入",
        TailnetNameRequiredForKey => "使用授權金鑰時請填寫名稱。",
        Lines => "線路",
        Ping => "測速",
        PingHelp => "測量所有線路延遲",
        NoLinesAvailable => "暫無可用線路",
        RefreshToSyncLines => "請重新整理帳號以同步可用線路。",
        EnhancedEncryption => "增強加密",
        Encrypted => "已加密",
        CopyLineName => "複製線路名稱",
        DismissError => "關閉錯誤提示",
        Smart => "智慧",
        Global => "全域",
        SmartModeHelp => "依規則智慧分流 (Ctrl+1)",
        GlobalModeHelp => "全部流量走代理 (Ctrl+2)",
        SystemProxy => "系統",
        Tun => "TUN",
        TunSwitchToSystemHelp => "切換至系統代理模式",
        TunSwitchToTunHelp => "切換至全域應用接管",
        TunEnableAdminHelp => "啟用全域應用接管（需一次管理員授權）",
        TunModeActiveA11y => "目前為全域應用接管",
        SystemModeActiveA11y => "目前為系統代理模式",
        SignInSubtitle => "貼上你的專屬連結以登入",
        SignInFieldLabel => "專屬連結",
        SignInPlaceholder => "https://.../sub/...",
        Paste => "貼上",
        ContinueAction => "繼續",
        SignInInviteHint => "或在邀請頁點擊一鍵登入即可自動綁定。",
        Language => "語言",
        LangFollowSystem => "跟隨系統",
        ConnectionCheck => "連線檢測",
        Check => "檢測",
        CheckFailed => "檢測失敗",
        Direct => "直連",
        CopyIp => "複製 IP 位址",
        AllAppRouting => "全域應用接管",
        Active => "已啟用",
        NeedsAdminApproval => "需要一次管理員授權",
        Account => "帳號",
        SignedOut => "未登入",
        SignOutEllipsis => "登出...",
        SignOut => "登出",
        Service => "服務",
        Details => "詳情",
        Core => "核心",
        Mode => "模式",
        ProtocolLabel => "協定",
        SignOutConfirmTitle => "登出帳號 %@？",
        SignOutConfirmBody => "重新登入需要你的專屬存取憑證。",
        RemoveTunConfirmTitle => "移除全域應用接管服務？",
        RemoveTunConfirmBody => "Chaka 將切回系統代理模式。",
        SoftwareUpdate => "軟體更新",
        UpdateAvailableTitle => "發現新版本 (%@)",
        UpdateRequiredTitle => "需要更新 (%@ 以上)",
        UpdateRequiredBody => "請更新至最新版本以繼續使用 Chaka。",
        DownloadUpdate => "下載更新",
        Dismiss => "忽略",
        CheckForUpdates => "檢查",
        Checking => "檢查中...",
        UpToDate => "已是最新",
        UpdateAvailableBadge => "可更新至 %@",
        UpdateRequiredBadge => "最低要求 %@",
        UpdateNotConfigured => "未設定更新來源",
        AutoCheckUpdates => "自動檢查更新",
        AutoInstallUpdates => "自動下載更新",
        AutoInstallUpdatesSubtitle => "在背景校驗並準備更新，重啟即可安裝",
        UpdateNow => "立即更新",
        RestartToUpdate => "重啟並更新",
        DownloadingUpdate => "正在下載更新... %@",
        VerifyingUpdate => "正在校驗更新...",
        InstallingUpdate => "正在準備重啟...",
        UpdateReadyToRestart => "版本 %@ 已準備就緒，重啟即可完成更新。",
        LaunchAtLogin => "開機自啟",
        LaunchAtLoginSubtitle => "登入 Linux 桌面時自動啟動 Chaka",
        SilentLaunch => "靜默啟動",
        SilentLaunchSubtitle => "啟動時常駐系統匣，不彈出主視窗",
        AutoSync => "定時同步",
        SyncEveryHours => "每 %@ 小時",
        SyncEveryMinutes => "每 %@ 分鐘",
        SettingsTabGeneral => "一般",
        SettingsTabNetwork => "網路",
        SettingsTabUpdates => "更新",
        SettingsTabAccount => "帳號",
        ManageTailnets => "管理 Tailnet",
        TailnetEmptySettings => "尚未新增任何 Tailnet。",
        ReleaseNotes => "更新說明",
        CopyInfo => "複製資訊",
        OpenSignIn => "前往登入",
        SignedOutSettingsPrompt => "使用專屬存取連結登入後即可同步線路與用量。",
        AppVersionLabel => "用戶端",
        ClearInput => "清除",
        AppearanceSection => "外觀",
        StartupSection => "啟動",
        AnnouncementDefaultTitle => "公告",
        GotIt => "知道了",
        OpenInBrowser => "在瀏覽器中開啟",
        ReloadPage => "重新載入",
        FailedToLoadPage => "頁面載入失敗",
        HelperOutdatedBanner => "背景網路服務有可用更新",
        HelperLegacyBanner => "背景網路服務需升級以啟用解耦架構",
        HelperIncompatibleBanner => "背景網路服務與目前版本不相容",
        UpdateService => "更新服務",
        HelperUpdateAvailable => "可更新",
        HelperUpgradeNeeded => "需要升級",
        HelperCoreLabel => "服務核心 %@",
        DebugConsoleTitle => "除錯主控台",
        DebugLive => "即時",
        DebugPaused => "已暫停",
        DebugPause => "暫停",
        DebugResume => "繼續",
        DebugClear => "清除",
        DebugCopyLogs => "複製",
        DebugCopied => "已複製",
        DebugSearchPlaceholder => "篩選日誌…",
        DebugAllLevels => "全部",
        DebugAllSources => "全部來源",
        DebugLogLevel => "核心層級",
        DebugNoLogs => "暫無日誌記錄",
        RegionUSDirect => "美國",
        RegionJPDirect => "日本",
        RegionJPResidential => "日本家寬",
        RegionCFRelay => "CDN 中轉",
        RegionOther => "其他",
        TagRelay => "中轉",
        TagResidential => "家寬",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_locales_have_non_empty_strings() {
        let keys = [
            L10nKey::Connect, L10nKey::Disconnect, L10nKey::Settings, L10nKey::QuitChaka,
            L10nKey::DebugConsoleTitle, L10nKey::DebugLive, L10nKey::DebugPaused,
            L10nKey::DebugPause, L10nKey::DebugResume, L10nKey::DebugClear,
            L10nKey::DebugCopyLogs, L10nKey::DebugCopied, L10nKey::DebugSearchPlaceholder,
            L10nKey::DebugAllLevels, L10nKey::DebugAllSources, L10nKey::DebugLogLevel,
            L10nKey::DebugNoLogs, L10nKey::LaunchAtLogin, L10nKey::SilentLaunch,
            L10nKey::TagRelay, L10nKey::TagResidential,
        ];
        for locale in [ResolvedLocale::En, ResolvedLocale::ZhHans, ResolvedLocale::ZhHant] {
            let l = L10n::new(locale);
            for key in keys {
                assert!(!l.text(key).trim().is_empty(), "{locale:?} missing {key:?}");
            }
        }
    }

    #[test]
    fn resolves_system_locale_tags() {
        assert_eq!(resolve_system("zh_TW.UTF-8"), ResolvedLocale::ZhHant);
        assert_eq!(resolve_system("zh-Hant-HK"), ResolvedLocale::ZhHant);
        assert_eq!(resolve_system("zh_CN.UTF-8"), ResolvedLocale::ZhHans);
        assert_eq!(resolve_system("en_US.UTF-8"), ResolvedLocale::En);
        assert_eq!(AppLanguage::from_wire("zh-Hans"), AppLanguage::ZhHans);
    }

    #[test]
    fn format_replaces_placeholders() {
        let l = L10n::new(ResolvedLocale::En);
        assert_eq!(l.format(L10nKey::SyncEveryHours, &["2"]), "Every 2h");
        assert_eq!(l.format(L10nKey::CopyIpFormat, &["100.64.0.1"]), "Copy IP (100.64.0.1)");
    }
}
