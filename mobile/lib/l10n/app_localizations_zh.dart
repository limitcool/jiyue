// ignore: unused_import
import 'package:intl/intl.dart' as intl;
import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Chinese (`zh`).
class AppLocalizationsZh extends AppLocalizations {
  AppLocalizationsZh([String locale = 'zh']) : super(locale);

  @override
  String get appTitle => '霁月 Jiyue';

  @override
  String get appMobileTitle => '霁月 Mobile';

  @override
  String get commonCancel => '取消';

  @override
  String get commonConfirm => '确定';

  @override
  String get commonClose => '关闭';

  @override
  String get commonBack => '返回';

  @override
  String get commonSave => '保存';

  @override
  String get commonCreate => '创建';

  @override
  String get commonDelete => '删除';

  @override
  String get commonRename => '重命名';

  @override
  String get commonCopy => '复制';

  @override
  String get commonRetry => '重试';

  @override
  String get commonManage => '管理';

  @override
  String get commonConfigure => '配置';

  @override
  String get commonLater => '稍后';

  @override
  String get commonAll => '全部';

  @override
  String get commonBookmarked => '已收藏';

  @override
  String get commonBookmark => '收藏';

  @override
  String get commonUnknown => '未知';

  @override
  String get commonRootDir => '根目录';

  @override
  String get commonSaveConfig => '保存配置';

  @override
  String get commonTestConnection => '测试连接';

  @override
  String get commonConnecting => '连接中...';

  @override
  String get commonTesting => '测试中...';

  @override
  String get commonClipboardEmpty => '剪贴板中没有文本内容';

  @override
  String get tabVault => '笔记库';

  @override
  String get tabInbox => '速记';

  @override
  String get tabSearch => '检索';

  @override
  String get tabSettings => '设置';

  @override
  String get syncBadgeLocal => '纯本地';

  @override
  String get syncBadgeExternal => '本地目录';

  @override
  String get syncButton => '同步';

  @override
  String get syncButtonBusy => '同步中...';

  @override
  String get syncButtonSetup => '配置同步';

  @override
  String get themeInkName => '墨 (Ink)';

  @override
  String get themeInkDesc => '深夜深黑与极客冰蓝 · OLED 纯粹夜间沉浸';

  @override
  String get themeFogName => '雾 (Fog)';

  @override
  String get themeFogDesc => '柔冷清透浅白与电光蓝 · 日间阅读清爽锐利';

  @override
  String get themePaperName => '纸 (Paper)';

  @override
  String get themePaperDesc => '温润宣纸墨韵与松石绿 · 拟物长篇专注阅读';

  @override
  String get themeMossName => '苔 (Moss)';

  @override
  String get themeMossDesc => '林间暗苔与青绿微光 · 静谧平和护眼';

  @override
  String get themeGraphiteName => '石墨 (Graphite)';

  @override
  String get themeGraphiteDesc => '工业石墨纯黑与暖橙焦点 · 沉稳内敛';

  @override
  String get languageSectionTitle => '界面语言';

  @override
  String get languageSystem => '跟随系统';

  @override
  String get languageSystemDesc => '自动匹配设备系统语言（中文 / English）';

  @override
  String get languageZh => '简体中文';

  @override
  String get languageEn => 'English';

  @override
  String get languageActive => '当前';

  @override
  String dailyHeroTitle(String date, String weekday) {
    return '今日速记 · $date $weekday';
  }

  @override
  String get dailyHeroSubtitle => '点击右侧按钮立即追加灵感便签';

  @override
  String get dailyHeroAction => '速记';

  @override
  String get weekdayMon => '周一';

  @override
  String get weekdayTue => '周二';

  @override
  String get weekdayWed => '周三';

  @override
  String get weekdayThu => '周四';

  @override
  String get weekdayFri => '周五';

  @override
  String get weekdaySat => '周六';

  @override
  String get weekdaySun => '周日';

  @override
  String get onboardingSettingsTooltip => '外观与设置';

  @override
  String get onboardingTitle => '选择或建立笔记库';

  @override
  String get onboardingSubtitle => '兼容 Obsidian 目录结构与 Markdown 纯文本，完全由你掌控。';

  @override
  String get onboardingQrTitle => '扫码导入 PC 笔记库';

  @override
  String get onboardingQrBadge => '跨端同步推荐';

  @override
  String get onboardingQrDesc =>
      '扫描桌面端「设置 -> 手机扫码同步」二维码，自动配置 S3 / WebDAV 前缀并拉取 PC 端的 Obsidian 笔记库。';

  @override
  String get onboardingQrNow => '立即扫码';

  @override
  String get onboardingPasteJson => '粘贴 JSON 代码';

  @override
  String get onboardingOpenFolderTitle => '打开手机现有文件夹';

  @override
  String get onboardingOpenFolderBadge => '适配 Obsidian 目录';

  @override
  String get onboardingOpenFolderDesc =>
      '直接挂载手机内部存储中的现有 Markdown 笔记目录（如已通过 Syncthing 或其他工具同步的库）。';

  @override
  String get onboardingCreateLocalTitle => '新建空白本地笔记库';

  @override
  String get onboardingCreateLocalBadge => '纯本地离线';

  @override
  String get onboardingCreateLocalDesc =>
      '创建一个干净空白的纯本地笔记库，不写任何示例文档，后续可随时在设置中绑定多库同步。';

  @override
  String get vaultDrawerTooltip => '目录侧边栏';

  @override
  String get vaultSearchHint => '搜索笔记标题、路径、正文或 #标签...';

  @override
  String get vaultClearSearchTooltip => '清空搜索';

  @override
  String vaultSectionNotes(int count) {
    return '笔记列表 ($count 篇)';
  }

  @override
  String get vaultViewFolder => '文件夹';

  @override
  String get vaultViewFlat => '平铺';

  @override
  String get vaultEmptyTitle => '当前笔记库为空';

  @override
  String get vaultNoMatchTitle => '未找到匹配的笔记';

  @override
  String get vaultEmptySyncSubtitle => '可点击右上角「同步」拉取 PC 笔记，或点击右下角新建笔记';

  @override
  String get vaultEmptyLocalSubtitle => '点击右下角「新建笔记」开始记录';

  @override
  String get vaultNoMatchSubtitle => '尝试调整搜索关键词或切换其他筛选标签';

  @override
  String get vaultNewNote => '新建笔记';

  @override
  String get vaultNewNoteTitleLabel => '笔记标题';

  @override
  String get vaultNewNoteTitleHint => '输入笔记标题...';

  @override
  String get vaultFolderEmptyTitle => '当前目录为空';

  @override
  String get vaultFolderEmptySubtitle => '该目录暂时没有笔记或已被移动';

  @override
  String get vaultBackToRoot => '返回根目录';

  @override
  String vaultFolderCount(int count) {
    return '$count 篇';
  }

  @override
  String vaultFolderTitleBoth(String name, int dirs, int notes) {
    return '$name ($dirs 文件夹 · $notes 篇)';
  }

  @override
  String vaultFolderTitleDirs(String name, int dirs) {
    return '$name ($dirs 文件夹)';
  }

  @override
  String vaultFolderTitleNotes(String name, int notes) {
    return '$name ($notes 篇)';
  }

  @override
  String get vaultDailyModalTitle => '追加今日速记随笔';

  @override
  String get vaultDailyModalSubtitle => '内容将自动附带时间戳写入今日日记';

  @override
  String get vaultDailyModalHint => '记录此刻灵感、待办或备忘...';

  @override
  String get vaultDailyModalSubmit => '追加到今日笔记';

  @override
  String drawerNoteCount(int count) {
    return '共 $count 篇笔记';
  }

  @override
  String get drawerCloseTooltip => '关闭侧边栏';

  @override
  String get drawerAllNotes => '全部笔记';

  @override
  String get drawerDirectory => '目录结构';

  @override
  String get drawerEmpty => '暂无笔记';

  @override
  String get drawerSwitchVault => '切换库';

  @override
  String get readerNotFoundTitle => '笔记不存在';

  @override
  String readerNotFoundSubtitle(String path) {
    return '该笔记可能已被移动或删除（$path）';
  }

  @override
  String get readerModeRead => '阅读';

  @override
  String get readerModeEdit => '编辑';

  @override
  String get readerAiTooltip => 'AI 智能润色 / 摘要';

  @override
  String get readerThemeTooltip => '切换墨/雾主题';

  @override
  String get readerMoreTooltip => '笔记详情与更多操作';

  @override
  String readerMetaLine(int chars, int outlinks, int backlinks) {
    return '$chars 字符 · 出链 $outlinks · 反链 $backlinks';
  }

  @override
  String get readerActionOutline => '大纲';

  @override
  String get readerActionLinks => '双链';

  @override
  String readerActionLinksCount(int count) {
    return '双链 ($count)';
  }

  @override
  String get readerBookmarkAdded => '已加入当前笔记库收藏';

  @override
  String get readerBookmarkRemoved => '已从收藏中移除';

  @override
  String get readerOpenUrlFailed => '无法打开外部链接';

  @override
  String get readerCreateLinkTitle => '双链目标尚未创建';

  @override
  String readerCreateLinkContent(String title) {
    return '笔记《$title》尚未创建，是否立即创建并进入编辑？';
  }

  @override
  String get readerCreateLinkAction => '创建笔记';

  @override
  String get readerOutlineTitle => '文档大纲';

  @override
  String readerOutlineSubtitle(int count) {
    return '共 $count 个章节标题，点击快速定位';
  }

  @override
  String get readerOutlineEmptyTitle => '当前笔记暂无各级标题';

  @override
  String get readerOutlineEmptySubtitle => '在正文中使用 # 语法添加标题后即可生成大纲';

  @override
  String get readerLinksTitle => '双向链接关联';

  @override
  String readerLinksSubtitle(int backlinks, int outlinks) {
    return '反链 $backlinks 篇 · 出链 $outlinks 个';
  }

  @override
  String get readerBacklinksHeader => '反向链接（引用了当前笔记）';

  @override
  String get readerBacklinksEmpty => '暂无其他笔记引用当前文档';

  @override
  String get readerOutlinksHeader => '正向出链（当前笔记指向）';

  @override
  String get readerOutlinksEmpty => '当前笔记未包含 [[双链]] 引用';

  @override
  String get readerMoreTitle => '笔记详情与操作';

  @override
  String get readerStatsHeader => '字数统计与元信息';

  @override
  String get readerStatCharsLabel => '总字符 / 有效字符';

  @override
  String readerStatCharsValue(int total, int nonSpace) {
    return '$total / $nonSpace 字';
  }

  @override
  String get readerStatLinesLabel => '总行数 / 预计阅读';

  @override
  String readerStatLinesValue(int lines, int minutes) {
    return '$lines 行 · 约 $minutes 分钟';
  }

  @override
  String get readerStatLinksLabel => '双向链接';

  @override
  String readerStatLinksValue(int outlinks, int backlinks) {
    return '出链 $outlinks 个 · 反链 $backlinks 篇';
  }

  @override
  String get readerStatModifiedLabel => '修改时间';

  @override
  String get readerStatPathLabel => '库内路径';

  @override
  String get readerDocActionsHeader => '文档操作';

  @override
  String get readerCopyAll => '复制全文';

  @override
  String get readerCopyAllDone => '已复制 Markdown 全文到剪贴板';

  @override
  String get readerExportShare => '导出分享';

  @override
  String get readerShareFallback => '当前环境不支持系统分享，已复制文件路径';

  @override
  String get readerDeleteNote => '删除笔记';

  @override
  String get readerRenameTitle => '重命名笔记';

  @override
  String get readerRenameLabel => '新笔记标题';

  @override
  String get readerRenameHint => '输入新的标题...';

  @override
  String readerRenameDone(String title) {
    return '已重命名为《$title》';
  }

  @override
  String get readerRenameFailed => '重命名失败：可能存在同名文件或标题包含非法字符';

  @override
  String readerDeleteConfirm(String title) {
    return '确定永久删除《$title》吗？该操作不可撤销。';
  }

  @override
  String get readerDeleteAction => '确认删除';

  @override
  String get readerDeleteFailed => '删除失败，请检查写入权限';

  @override
  String get readerAiEmpty => '笔记内容为空，无法处理';

  @override
  String get readerAiReplaced => '已更新笔记内容';

  @override
  String get readerAiInserted => '已插入内容到末尾';

  @override
  String get readerAiSaveFailed => '保存更新失败';

  @override
  String get editorSaveFailed => '保存失败，请检查写入权限';

  @override
  String get editorAiEmpty => '笔记内容为空，无法润色';

  @override
  String get editorSaving => '保存中';

  @override
  String get editorDone => '完成';

  @override
  String get editorAiPolish => 'AI 润色';

  @override
  String get editorToolWikilink => '双链';

  @override
  String get editorToolH1 => '大标题';

  @override
  String get editorToolH2 => '二级标题';

  @override
  String get editorToolTodo => '待办';

  @override
  String get editorToolBold => '粗体';

  @override
  String get editorToolCode => '代码';

  @override
  String get editorToolQuote => '> 引用';

  @override
  String get editorToolQuoteTooltip => '引用块';

  @override
  String get editorBodyHint => '开始书写笔记正文 (支持标准 Markdown 及 [[双链]])...';

  @override
  String get inboxSavedStream => '已记入随手记';

  @override
  String get inboxSavedTodo => '已添加待办';

  @override
  String get inboxSavedDaily => '已追加到今日日记';

  @override
  String get inboxImageImported => '图片已导入随手记';

  @override
  String get inboxEntryRemoved => '已移除条目';

  @override
  String get inboxQuickCapture => '快速捕捉';

  @override
  String get inboxTodayDaily => '今日日记';

  @override
  String get inboxHintStream => '记录此刻想法、摘录或备忘，写入随手记...';

  @override
  String get inboxHintTodo => '输入待办事项（将写入 - [ ] ）...';

  @override
  String get inboxHintDaily => '追加到今日日记的时间线...';

  @override
  String get inboxModeStream => '随手记';

  @override
  String get inboxModeTodo => '待办';

  @override
  String get inboxModeDaily => '日记';

  @override
  String get inboxImportImageTooltip => '导入图片到随手记';

  @override
  String get inboxRecord => '记录';

  @override
  String inboxTabStreamCount(int count) {
    return '随手记 ($count)';
  }

  @override
  String inboxTabTodosCount(int count) {
    return '笔记待办 ($count)';
  }

  @override
  String get inboxHideDone => '隐藏已完成';

  @override
  String get inboxShowDone => '显示已完成';

  @override
  String get inboxEmptyTitle => '暂无随手记';

  @override
  String inboxEmptySubtitle(String path) {
    return '上方输入灵感即可写入 $path，或从其他应用分享图文到这里';
  }

  @override
  String get inboxCopyTooltip => '复制内容';

  @override
  String get inboxCopied => '已复制随手记内容';

  @override
  String get inboxRemoveTooltip => '移除条目';

  @override
  String get inboxTodosEmptyTitle => '没有待处理的笔记待办';

  @override
  String get inboxTodosEmptySubtitle => '在随手记、日记或笔记中使用 - [ ] 即可在这里汇总并原地勾选';

  @override
  String get inboxGroupToday => '今日日记';

  @override
  String get inboxGroupCore => '核心目录';

  @override
  String get inboxGroupNote => '笔记';

  @override
  String get settingsTitle => '外观与笔记库设置';

  @override
  String get settingsSubtitle => '与桌面端共享同一套 SSOT 主题与多库存储配置';

  @override
  String get settingsThemeSection => '主题外观';

  @override
  String get settingsThemeActive => '使用中';

  @override
  String settingsVaultsSection(int count) {
    return '笔记库管理 ($count 个)';
  }

  @override
  String settingsVaultBadge(String badge, int count) {
    return '$badge · $count 篇';
  }

  @override
  String get settingsVaultNotOpen => '未打开';

  @override
  String get settingsSwitchManage => '切换 / 管理';

  @override
  String get settingsCopyPath => '复制路径';

  @override
  String get settingsPathCopied => '笔记库路径已复制到剪贴板';

  @override
  String get settingsImportSection => '跨端配置导入';

  @override
  String get settingsImportBadge => '免手动输入';

  @override
  String get settingsImportDesc =>
      '扫描 PC 端设置弹窗中「手机扫码同步」展示的二维码，自动建立同步笔记库并导入 S3 / WebDAV、Memos 与 AI 配置。';

  @override
  String get settingsScanImport => '扫码导入';

  @override
  String get settingsPasteCode => '粘贴代码';

  @override
  String get settingsImportSummaryNone => '已导入配置';

  @override
  String settingsImportSummary(String items) {
    return '当前已配置: $items';
  }

  @override
  String settingsSummaryAi(int count) {
    return 'AI ($count 服务商)';
  }

  @override
  String get settingsSummaryMemos => 'Memos (已绑定)';

  @override
  String get settingsAiSection => 'AI 助手';

  @override
  String settingsAiDefault(String name) {
    return '默认服务: $name';
  }

  @override
  String get settingsAiUnconfigured => '未配置 AI 服务商';

  @override
  String settingsAiModel(String model) {
    return '模型: $model';
  }

  @override
  String get settingsAiAddHint => '点击右侧以添加 OpenAI 或 Anthropic 服务';

  @override
  String get settingsSyncSection => '当前库云端同步';

  @override
  String settingsSyncS3Bucket(String bucket) {
    return 'S3 存储桶: $bucket';
  }

  @override
  String get settingsSyncLocal => '当前为纯本地笔记库';

  @override
  String settingsSyncPrefix(String prefix) {
    return '前缀: $prefix';
  }

  @override
  String get settingsSyncBucketRoot => '(桶根目录)';

  @override
  String settingsSyncDavRoot(String root) {
    return '远端目录: $root';
  }

  @override
  String get settingsSyncAddHint => '可随时绑定 S3 或 WebDAV 实现跨端漫游';

  @override
  String get settingsMemosSection => 'Memos 速记';

  @override
  String settingsMemosEndpoint(String endpoint) {
    return '端点: $endpoint';
  }

  @override
  String get settingsMemosUnconfigured => '未配置 Memos 服务';

  @override
  String get settingsMemosSavedHint => 'Token 已保存（移动端仅支持配置与测试连接，发布/同步请在桌面端使用）';

  @override
  String get settingsMemosAddHint => '移动端仅支持配置与测试连接，发布/同步请在桌面端使用';

  @override
  String get settingsAboutSection => '关于应用';

  @override
  String get settingsUpdateSection => '版本与更新';

  @override
  String settingsVersionFoss(String version) {
    return '当前版本: v$version (FOSS)';
  }

  @override
  String settingsVersion(String version) {
    return '当前版本: v$version';
  }

  @override
  String get settingsOpenReleases => '开源发布页';

  @override
  String get settingsCheckingUpdate => '检查中...';

  @override
  String get settingsCheckUpdate => '检查更新';

  @override
  String get settingsReleaseLinkCopied => '已复制发布页链接至剪贴板，请在浏览器中打开';

  @override
  String settingsAlreadyLatest(String version) {
    return '当前已是最新版本 v$version';
  }

  @override
  String settingsCheckUpdateFailed(String error) {
    return '检查更新失败: $error';
  }

  @override
  String get settingsOpenInBrowser => '前往网页查看';

  @override
  String get vaultSwitcherTitle => '笔记库切换与管理';

  @override
  String get vaultSwitcherSubtitle => '支持纯本地目录、外部 Obsidian 文件夹与多 S3 前缀隔离';

  @override
  String get vaultSwitcherEmptyTitle => '尚未添加笔记库';

  @override
  String get vaultSwitcherEmptySubtitle => '请使用下方入口新建、打开或扫码导入';

  @override
  String get vaultSwitcherAddHeader => '添加笔记库';

  @override
  String get vaultSwitcherOpenFolder => '打开文件夹';

  @override
  String get vaultSwitcherNewLocal => '新建空白库';

  @override
  String get vaultSwitcherRemoveTooltip => '从列表移除';

  @override
  String get vaultSwitcherRemoveTitle => '移除笔记库';

  @override
  String vaultSwitcherRemoveContent(String name) {
    return '确认从列表移除笔记库「$name」？手机硬盘中的原有文件夹与 Markdown 文件不会被删除。';
  }

  @override
  String get vaultSwitcherRemoveAction => '仅从列表移除';

  @override
  String get vaultActionDefaultName => '我的笔记';

  @override
  String get vaultActionCreateTitle => '新建纯本地笔记库';

  @override
  String get vaultActionCreateLabel => '笔记库名称';

  @override
  String get vaultActionCreateHint => '例如：个人知识库、工作随记...';

  @override
  String get vaultActionCreateDesc =>
      '将创建空白纯本地目录，不写入任何示例笔记，后续随时可在设置中绑定 S3 / WebDAV 同步。';

  @override
  String vaultActionCreated(String name) {
    return '已创建纯本地笔记库「$name」';
  }

  @override
  String get vaultActionPermTitle => '需要文件访问权限';

  @override
  String get vaultActionPermContent =>
      '打开手机本地的 Obsidian 文件夹需要授予「所有文件访问」权限，授权后才能直接读写目录中的 Markdown 与附件。';

  @override
  String get vaultActionPermGrant => '前往授权';

  @override
  String get vaultActionPermDenied => '未获得存储访问权限，无法打开外部文件夹';

  @override
  String vaultActionOpened(String name, int count) {
    return '已打开目录「$name」，共索引 $count 篇笔记';
  }

  @override
  String get vaultActionManualPathTitle => '指定笔记库文件夹路径';

  @override
  String get vaultActionManualPathLabel => '文件夹绝对路径';

  @override
  String get vaultActionManualPathHint =>
      '例如: /storage/emulated/0/Documents/Obsidian';

  @override
  String get vaultActionManualPathOpen => '打开目录';

  @override
  String get vaultActionInvalidConfig => '未识别到有效的霁月配置代码';

  @override
  String vaultActionParseFailed(String error) {
    return '配置代码解析失败: $error';
  }

  @override
  String get vaultActionImportTitle => '确认导入 PC 端配置';

  @override
  String get vaultActionImportSubtitleSync => '包含存储同步配置，可一键建库并同步 PC 笔记';

  @override
  String get vaultActionImportSubtitlePlain => '包含跨端服务配置';

  @override
  String get vaultActionImportModeNew => '新建同步笔记库';

  @override
  String get vaultActionImportModeCurrent => '应用到当前库';

  @override
  String get vaultActionImportNameLabel => '新建笔记库名称';

  @override
  String get vaultActionImportNameHint => '默认与 PC 端笔记库同名';

  @override
  String get vaultActionImportS3Header => 'S3 云端存储配置';

  @override
  String vaultActionImportBucket(String bucket) {
    return '存储桶: $bucket';
  }

  @override
  String vaultActionImportEndpoint(String endpoint) {
    return '端点: $endpoint';
  }

  @override
  String vaultActionImportPrefix(String prefix) {
    return '路径前缀: $prefix';
  }

  @override
  String get vaultActionImportDavHeader => 'WebDAV 同步配置';

  @override
  String vaultActionImportDavRoot(String root) {
    return '远端路径: $root';
  }

  @override
  String get vaultActionImportPullTitle => '导入后立即从云端同步';

  @override
  String get vaultActionImportPullSubtitle => '自动拉取 PC 端笔记目录与 Markdown 文件';

  @override
  String vaultActionImportAiHeader(int count) {
    return 'AI 助手配置 ($count 个服务商)';
  }

  @override
  String get vaultActionImportMemosHeader => 'Memos 备忘录配置';

  @override
  String vaultActionImportMemosEndpoint(String endpoint) {
    return '服务端点: $endpoint';
  }

  @override
  String get vaultActionImportMemosToken => '访问密钥: 已包含凭据';

  @override
  String get vaultActionImporting => '正在应用...';

  @override
  String get vaultActionImportConfirm => '确认导入';

  @override
  String get vaultActionImportDone => 'PC 端配置已导入并生效';

  @override
  String vaultActionImportSyncFailed(String message) {
    return '库已配置，但首次拉取未成功：$message';
  }

  @override
  String shareSavedFiles(int count) {
    return '已将 $count 个分享文件存入随手记与附件目录';
  }

  @override
  String get shareImportFilesFailed => '导入分享文件失败';

  @override
  String get shareTargetTodo => '笔记待办';

  @override
  String shareSavedTo(String target) {
    return '已将分享内容存入$target';
  }

  @override
  String get shareTitleFiles => '导入分享的文件到随手记';

  @override
  String get shareTitleText => '收集分享内容到霁月';

  @override
  String shareSubtitleFiles(int count) {
    return '共 $count 个文件，将保存至笔记库附件目录并写入随手记';
  }

  @override
  String get shareSubtitleText => '可编辑内容后存入随手记、笔记待办或今日日记';

  @override
  String get shareLabelFilesNote => '附带说明（可选）';

  @override
  String get shareLabelText => '内容';

  @override
  String get shareHintFilesNote => '为导入的附件添加一条随手记说明...';

  @override
  String get shareHintText => '分享文本内容...';

  @override
  String get shareSubmitFiles => '导入并记录';

  @override
  String get shareSubmitText => '存入笔记库';

  @override
  String get s3Title => '笔记库同步设置';

  @override
  String s3Subtitle(String name) {
    return '当前库：$name（多库按前缀独立隔离）';
  }

  @override
  String get s3TabS3 => 'S3 对象存储';

  @override
  String get s3EndpointLabel => 'S3 服务端点 (Endpoint URL)';

  @override
  String get s3EndpointHint => '例如: https://s3.init.cool 或 R2 端点';

  @override
  String get s3BucketLabel => '存储桶 (Bucket)';

  @override
  String get s3BucketHint => '例如: jiyue';

  @override
  String get s3RegionLabel => '区域 (Region)';

  @override
  String get s3AccessKeyLabel => 'Access Key ID';

  @override
  String get s3AccessKeyHint => '输入 S3 访问密钥 ID';

  @override
  String get s3SecretKeyLabel => 'Secret Access Key';

  @override
  String get s3SecretKeyHint => '输入 S3 私有访问密钥';

  @override
  String get s3PrefixLabel => '路径前缀 (Root Prefix, 用于多库隔离)';

  @override
  String get s3PrefixHint => '例如: jiyue/MyObsidian/ (需与 PC 端一致)';

  @override
  String get s3PathStyleTitle => '路径寻址模式 (Path-Style)';

  @override
  String get s3PathStyleSubtitle => '适用于 MinIO、RustFS 与私有 S3 服务';

  @override
  String get s3DavEndpointLabel => 'WebDAV 服务端点 (Endpoint URL)';

  @override
  String get s3DavEndpointHint => '例如: https://dav.jianguoyun.com/dav/';

  @override
  String get s3DavUserLabel => '用户名';

  @override
  String get s3DavUserHint => '输入 WebDAV 登录账号';

  @override
  String get s3DavPassLabel => '应用密码 / Token';

  @override
  String get s3DavPassHint => '输入 WebDAV 授权密码';

  @override
  String get s3DavRootLabel => '远端目录路径 (Root)';

  @override
  String get s3DavRootHint => '例如: jiyue/MyObsidian/';

  @override
  String get s3NeedFields => '请先填写 S3 端点 URL 与存储桶名称';

  @override
  String get s3NeedDavEndpoint => '请先填写 WebDAV 服务端点 URL';

  @override
  String get s3TestingMsg => '正在通过 Rust 引擎校验可达性、列举与写入权限...';

  @override
  String get s3TestOk => '连接校验通过（可读可写）';

  @override
  String get s3TestFailed => '连接校验失败';

  @override
  String get s3SaveMissing => 'S3 存储桶端点与名称不可为空';

  @override
  String get s3SaveDone => '已为当前笔记库保存 S3 同步配置';

  @override
  String get s3DavSaveMissing => 'WebDAV 服务端点不可为空';

  @override
  String get s3DavSaveDone => '已为当前笔记库保存 WebDAV 同步配置';

  @override
  String get s3UnbindDone => '已解绑远端同步，笔记库已转为纯本地模式';

  @override
  String get s3TestingBtn => '校验中...';

  @override
  String get s3TestBtn => '测试连通性';

  @override
  String get s3UnbindBtn => '解除云端同步绑定（保留本地笔记）';

  @override
  String get memosTitle => 'Memos 备忘录服务配置';

  @override
  String get memosSubtitle => '绑定私有部署或云端 Memos 实例';

  @override
  String get memosEndpointLabel => 'Memos 服务端点 (Endpoint URL)';

  @override
  String get memosEndpointHint => '例如: https://memo.init.cool';

  @override
  String get memosTokenLabel => 'Access Token (个人访问令牌)';

  @override
  String get memosTokenHint => '例如: memos_pat_xxx';

  @override
  String get memosNeedEndpoint => '请先填写 Memos 服务地址';

  @override
  String get memosConnecting => '正在连接 Memos 服务...';

  @override
  String memosTestOk(int ms, int status) {
    return 'Memos 服务响应正常 (${ms}ms, HTTP $status)';
  }

  @override
  String memosTestFailed(String error) {
    return '连接 Memos 失败: $error';
  }

  @override
  String get memosSaveMissing => '服务地址不可为空';

  @override
  String get memosSaveDone => 'Memos 备忘录配置已保存';

  @override
  String get aiTitle => 'AI 助手与服务商管理';

  @override
  String get aiSubtitle => '配置 OpenAI 兼容或 Anthropic 模型服务并测试连通性';

  @override
  String get aiEnableTitle => '开启 AI 智能润色与提炼';

  @override
  String get aiEnableSubtitle => '在阅读器与编辑器中提供多风格润色及摘要提炼';

  @override
  String aiConfiguredHeader(int count) {
    return '已配置服务商 ($count)';
  }

  @override
  String get aiAddProvider => '新增服务商';

  @override
  String get aiEmptyTitle => '尚未配置 AI 服务商';

  @override
  String get aiEmptySubtitle => '点击右上角「新增服务商」或通过扫描 PC 端二维码一键导入';

  @override
  String get aiCurrentDefault => '当前默认';

  @override
  String get aiEditTooltip => '编辑服务商';

  @override
  String get aiDeleteTooltip => '删除服务商';

  @override
  String get aiKeySet => '密钥状态: 已配置';

  @override
  String get aiKeyUnset => '密钥状态: 未配置 API Key';

  @override
  String get aiSetDefault => '设为默认模型';

  @override
  String get aiDefaultModel => '默认对话模型';

  @override
  String get aiSaveApply => '保存并应用 AI 设置';

  @override
  String get aiSaved => 'AI 配置已成功保存';

  @override
  String aiProbing(String name) {
    return '正在探测 $name 连接...';
  }

  @override
  String aiProbeOk(int ms, String model) {
    return '连接成功 (${ms}ms) · 模型 $model 响应正常';
  }

  @override
  String aiProbeFailed(String error) {
    return '连接测试失败: $error';
  }

  @override
  String get aiDialogAddTitle => '添加 AI 服务商';

  @override
  String aiDialogEditTitle(String name) {
    return '编辑服务商「$name」';
  }

  @override
  String get aiFieldNameLabel => '服务商名称';

  @override
  String get aiFieldNameHint => '例如: Init AI / DeepSeek / 本地 Ollama';

  @override
  String get aiFieldProtocolLabel => '接口协议';

  @override
  String get aiProtocolOpenAi => 'OpenAI 兼容';

  @override
  String get aiProtocolAnthropic => 'Anthropic (Claude)';

  @override
  String get aiFieldBaseUrlLabel => '接口端点 (Base URL)';

  @override
  String get aiFieldBaseUrlHint => '例如: https://api.ai.init.cool';

  @override
  String get aiFieldModelHint => '例如: deepseek-flash-eco / deepseek-chat';

  @override
  String get aiFieldApiKeyLabel => 'API 密钥 (API Key)';

  @override
  String get aiFieldApiKeyHint => '输入该服务商的 API Key';

  @override
  String get aiTestModelHeader => '指定测试模型与连通性';

  @override
  String get aiTestModelHint => '测试用指定模型 (留空默认使用上方对话模型)';

  @override
  String get aiProbingBtn => '探测中...';

  @override
  String get aiNeedBaseUrl => '请先填写接口端点';

  @override
  String get aiDialogTesting => '正在测试连接中...';

  @override
  String aiDialogTestOk(int ms, String model) {
    return '连接成功 (${ms}ms) · 模型 $model';
  }

  @override
  String aiDialogTestFailed(String error) {
    return '失败: $error';
  }

  @override
  String get aiSaveProvider => '保存服务商';

  @override
  String get aiSaveProviderMissing => '请填写完整的服务商名称、端点及默认模型';

  @override
  String get polishStyleSmart => '智能润色';

  @override
  String get polishStyleProfessional => '学术专业';

  @override
  String get polishStyleCasual => '生动通俗';

  @override
  String get polishStyleSummarize => '提炼摘要';

  @override
  String get polishTitle => 'AI 智能润色';

  @override
  String get polishEmptyInput => '请先提供需要润色或总结的文本';

  @override
  String get polishCopied => '已复制润色内容到剪贴板';

  @override
  String get polishNoProviderTitle => '未检测到已配置的 AI 服务商';

  @override
  String get polishNoProviderSubtitle => '请在设置中配置服务商，或使用「扫码导入」同步 PC 端配置';

  @override
  String get polishInsertBelow => '插入下方';

  @override
  String get polishReplace => '替换原内容';

  @override
  String polishGenerating(String style) {
    return '正在使用 $style 模式生成，请稍候...';
  }

  @override
  String polishReshaping(String style) {
    return '正在以「$style」风格重塑文本...';
  }

  @override
  String get polishFailedTitle => '润色请求失败';

  @override
  String get polishIdleHint => '选择上方风格后开始润色';

  @override
  String get qrNoCamera => '未检测到可用摄像头，可改用相册图片或粘贴代码导入';

  @override
  String qrCameraInitFailed(String error) {
    return '摄像头初始化失败：$error';
  }

  @override
  String qrPreviewFailed(String error) {
    return '无法开启相机预览：$error';
  }

  @override
  String get qrNotFoundInImage => '未能在所选图片中识别到有效二维码';

  @override
  String qrReadImageFailed(String error) {
    return '读取二维码图片失败：$error';
  }

  @override
  String get qrTitle => '扫描电脑配置二维码';

  @override
  String get qrTorchTooltip => '补光灯';

  @override
  String get qrSwitchCameraTooltip => '切换摄像头';

  @override
  String get qrUnavailableTitle => '相机不可用';

  @override
  String get qrUnavailableSubtitle => '请通过下方从相册选图或剪贴板导入';

  @override
  String get qrGuide => '将取景框对准 PC 端「设置 -> 手机扫码同步」二维码';

  @override
  String get qrScanningImage => '识别中...';

  @override
  String get qrPickGallery => '相册二维码';

  @override
  String get qrPasteConfig => '粘贴配置代码';

  @override
  String get updateCopyNotice => '未能直接打开浏览器，已将下载链接复制到剪贴板。';

  @override
  String get updateReleaseLinkCopied => '已复制 GitHub 发布页链接至剪贴板';

  @override
  String get updateUpToDateTitle => '当前已是最新版本';

  @override
  String get updateUpToDateSubtitle => '暂无可用更新，您已享受最新特性与安全优化。';

  @override
  String get updateNewVersionTitle => '发现新版本';

  @override
  String updateCurrentVersion(String version) {
    return '当前版本: v$version';
  }

  @override
  String updatePackageSize(String size) {
    return '安装包: $size';
  }

  @override
  String get updateDownloading => '下载中';

  @override
  String updateDownloadingProgress(String received, String total) {
    return '正在下载安装包 ($received / $total)';
  }

  @override
  String updateDownloadingBytes(String received) {
    return '正在下载安装包 ($received)';
  }

  @override
  String get updateWaitingPermission =>
      '安装包已下载完成。请在系统设置中开启“允许安装来自此来源的应用”，返回后点击“继续安装”。';

  @override
  String get updateReadyToInstall => '已拉起系统安装界面；若未自动弹出，可点击下方“重新安装”。';

  @override
  String get updateNotesHeader => '更新日志';

  @override
  String get updateNotesEmpty => '本次更新包含了性能改进与功能优化。';

  @override
  String get updateCancelDownload => '取消下载';

  @override
  String get updatePermissionSettings => '权限设置';

  @override
  String get updateContinueInstall => '继续安装';

  @override
  String get updateReinstall => '重新安装';

  @override
  String get updateBrowser => '浏览器';

  @override
  String get updateRetryDownload => '重试下载';

  @override
  String get updateOpenReleasePage => '打开发布页';

  @override
  String get updateCopyReleaseUrlTooltip => '复制发布页链接';

  @override
  String get updateViewInBrowserTooltip => '在浏览器中查看';

  @override
  String updateNowWithSize(String size) {
    return '立即更新 ($size)';
  }

  @override
  String get updateNow => '立即下载更新';

  @override
  String get updateGoToReleases => '前往发布页';

  @override
  String get s3E2eeLabel => '端到端加密口令（可选）';

  @override
  String get s3E2eeHint => '留空则明文同步；已配置请勿清空，以免上传未加密内容';

  @override
  String syncOkSummary(int uploaded, int downloaded, int conflicts) {
    return '同步完成：上传 $uploaded 篇，下载 $downloaded 篇，冲突 $conflicts 处';
  }

  @override
  String syncOkTargetReset(int uploaded, int downloaded, int conflicts) {
    return '检测到同步目标变更，已重置本地同步基线 · 上传 $uploaded 篇，下载 $downloaded 篇，冲突 $conflicts 处';
  }

  @override
  String get editorUnsavedTitle => '放弃未保存的修改？';

  @override
  String get editorUnsavedBody => '返回将会丢弃本次编辑内容。';

  @override
  String get editorDiscard => '放弃修改';

  @override
  String get editorKeepEditing => '继续编辑';

  @override
  String get editorSaveAndExit => '保存并退出';

  @override
  String get editorDraftFoundTitle => '发现未保存的草稿';

  @override
  String get editorDraftFoundBody => '上次离开应用时有尚未保存的编辑内容，是否恢复？';

  @override
  String get editorDraftRestore => '恢复草稿';

  @override
  String get editorDraftDiscard => '丢弃草稿';

  @override
  String get editorExternalConflictTitle => '检测到外部修改';

  @override
  String get editorExternalConflictBody => '此笔记在你编辑期间已被外部程序或同步修改。覆盖会丢失外部内容。';

  @override
  String get editorOverwrite => '保留我的并覆盖';

  @override
  String get editorReloadDisk => '重载磁盘版本';

  @override
  String get noteReadOnlyNonUtf8 => '此文件不是 UTF-8 编码，已按只读模式打开以防损坏原字节。';

  @override
  String readerImageMissing(String path) {
    return '找不到图片：$path';
  }

  @override
  String get vaultCreateFailed => '无法创建笔记（可能已存在同名笔记）';

  @override
  String get encCardTitle => '已加密内容块';

  @override
  String get encCardSubtitle => 'Argon2id + XChaCha20 · 点击解锁查看或编辑';

  @override
  String get encCardUnlockBtn => '解锁查看';

  @override
  String get encUnlockTitle => '解锁加密内容块';

  @override
  String get encUnlockPassHint => '输入加密口令';

  @override
  String get encUnlockVerifying => '正在验证…';

  @override
  String encUnlockFailed(String error) {
    return '解锁失败：$error';
  }

  @override
  String get encViewTitle => '已解密内容（仅保存在内存中）';

  @override
  String get encViewSubtitle => '切换后台将自动关闭并擦除明文';

  @override
  String get encViewSaveBtn => '保存并重新加密';

  @override
  String get encViewDecryptPermBtn => '永久解密为明文';

  @override
  String get encViewCopyBtn => '复制明文';

  @override
  String get encViewCopied => '已复制解密内容';

  @override
  String get encViewSaved => '已保存并重新加密';

  @override
  String get encViewDecrypted => '已永久解密为明文';

  @override
  String get encCreateTitle => '加密内容块';

  @override
  String get encCreateTextLabel => '要加密的内容';

  @override
  String get encCreateTextHint => '输入需要加密保护的文字…';

  @override
  String get encCreatePassHint => '输入加密口令';

  @override
  String get encCreateConfirmHint => '再次输入确认口令';

  @override
  String get encCreatePassEmpty => '口令不能为空';

  @override
  String get encCreatePassMismatch => '两次输入的口令不一致';

  @override
  String get encCreateTextEmpty => '请输入要加密的内容';

  @override
  String get encCreateIrrecoverableWarn =>
      '请务必牢记此口令：本地不会保存你的口令，一旦忘记，加密内容将永久无法找回。';

  @override
  String get encCreateBtn => '加密并插入';

  @override
  String get encCreateSuccess => '已加密内容块';

  @override
  String get encEditorToolLabel => '加密';

  @override
  String get encEditorMenuLabel => '加密选中内容';

  @override
  String get lanUnlockTitle => '确认解锁桌面端霁月？';

  @override
  String get lanUnlockSubtitle => '局域网一次性令牌，确认后将立即解锁电脑端并作废。';

  @override
  String lanUnlockHost(String host) {
    return '目标地址：$host';
  }

  @override
  String get lanUnlockConfirmBtn => '确认解锁';

  @override
  String get lanUnlockSuccess => '已发送解锁确认，电脑端正在解锁';

  @override
  String lanUnlockFailed(String error) {
    return '解锁请求失败：$error';
  }

  @override
  String get graphTitle => '知识图谱';

  @override
  String get graphLocalTitle => '局部图谱';

  @override
  String get graphModeGlobal => '全局';

  @override
  String get graphModeLocal => '局部';

  @override
  String get graphDepth1 => '1 跳';

  @override
  String get graphDepth2 => '2 跳';

  @override
  String get graphFilterTooltip => '筛选与选项';

  @override
  String get graphSearchHint => '筛选节点标题或标签…';

  @override
  String get graphTagAll => '全部标签';

  @override
  String get graphShowIsolated => '显示孤立笔记';

  @override
  String get graphShowIsolatedSub => '展示暂无双链连接的笔记';

  @override
  String graphStats(int nodes, int edges) {
    return '$nodes 节点 · $edges 连线';
  }

  @override
  String get graphEmptyTitle => '暂无可展示的图谱节点';

  @override
  String get graphEmptySubtitle => '在笔记中使用 [[双链]] 连接思路，或调整上方筛选条件';

  @override
  String get graphZoomInTooltip => '放大';

  @override
  String get graphZoomOutTooltip => '缩小';

  @override
  String get graphFitTooltip => '适应屏幕';

  @override
  String graphNodeLinksCount(int count) {
    return '$count 条连接';
  }

  @override
  String get graphOpenNote => '打开笔记';

  @override
  String get graphFocusLocal => '看局部图谱';

  @override
  String get graphResetGlobal => '查看全局图谱';

  @override
  String get vaultGraphTooltip => '知识图谱';

  @override
  String get drawerGraph => '知识图谱';

  @override
  String get readerOpenLocalGraph => '查看局部图谱';
}
