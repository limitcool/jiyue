import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_zh.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('zh'),
  ];

  /// No description provided for @appTitle.
  ///
  /// In zh, this message translates to:
  /// **'霁月 Jiyue'**
  String get appTitle;

  /// No description provided for @appMobileTitle.
  ///
  /// In zh, this message translates to:
  /// **'霁月 Mobile'**
  String get appMobileTitle;

  /// No description provided for @commonCancel.
  ///
  /// In zh, this message translates to:
  /// **'取消'**
  String get commonCancel;

  /// No description provided for @commonConfirm.
  ///
  /// In zh, this message translates to:
  /// **'确定'**
  String get commonConfirm;

  /// No description provided for @commonClose.
  ///
  /// In zh, this message translates to:
  /// **'关闭'**
  String get commonClose;

  /// No description provided for @commonBack.
  ///
  /// In zh, this message translates to:
  /// **'返回'**
  String get commonBack;

  /// No description provided for @commonSave.
  ///
  /// In zh, this message translates to:
  /// **'保存'**
  String get commonSave;

  /// No description provided for @commonCreate.
  ///
  /// In zh, this message translates to:
  /// **'创建'**
  String get commonCreate;

  /// No description provided for @commonDelete.
  ///
  /// In zh, this message translates to:
  /// **'删除'**
  String get commonDelete;

  /// No description provided for @commonRename.
  ///
  /// In zh, this message translates to:
  /// **'重命名'**
  String get commonRename;

  /// No description provided for @commonCopy.
  ///
  /// In zh, this message translates to:
  /// **'复制'**
  String get commonCopy;

  /// No description provided for @commonRetry.
  ///
  /// In zh, this message translates to:
  /// **'重试'**
  String get commonRetry;

  /// No description provided for @commonManage.
  ///
  /// In zh, this message translates to:
  /// **'管理'**
  String get commonManage;

  /// No description provided for @commonConfigure.
  ///
  /// In zh, this message translates to:
  /// **'配置'**
  String get commonConfigure;

  /// No description provided for @commonLater.
  ///
  /// In zh, this message translates to:
  /// **'稍后'**
  String get commonLater;

  /// No description provided for @commonAll.
  ///
  /// In zh, this message translates to:
  /// **'全部'**
  String get commonAll;

  /// No description provided for @commonBookmarked.
  ///
  /// In zh, this message translates to:
  /// **'已收藏'**
  String get commonBookmarked;

  /// No description provided for @commonBookmark.
  ///
  /// In zh, this message translates to:
  /// **'收藏'**
  String get commonBookmark;

  /// No description provided for @commonUnknown.
  ///
  /// In zh, this message translates to:
  /// **'未知'**
  String get commonUnknown;

  /// No description provided for @commonRootDir.
  ///
  /// In zh, this message translates to:
  /// **'根目录'**
  String get commonRootDir;

  /// No description provided for @commonSaveConfig.
  ///
  /// In zh, this message translates to:
  /// **'保存配置'**
  String get commonSaveConfig;

  /// No description provided for @commonTestConnection.
  ///
  /// In zh, this message translates to:
  /// **'测试连接'**
  String get commonTestConnection;

  /// No description provided for @commonConnecting.
  ///
  /// In zh, this message translates to:
  /// **'连接中...'**
  String get commonConnecting;

  /// No description provided for @commonTesting.
  ///
  /// In zh, this message translates to:
  /// **'测试中...'**
  String get commonTesting;

  /// No description provided for @commonClipboardEmpty.
  ///
  /// In zh, this message translates to:
  /// **'剪贴板中没有文本内容'**
  String get commonClipboardEmpty;

  /// No description provided for @tabVault.
  ///
  /// In zh, this message translates to:
  /// **'笔记库'**
  String get tabVault;

  /// No description provided for @tabInbox.
  ///
  /// In zh, this message translates to:
  /// **'速记'**
  String get tabInbox;

  /// No description provided for @tabSearch.
  ///
  /// In zh, this message translates to:
  /// **'检索'**
  String get tabSearch;

  /// No description provided for @tabSettings.
  ///
  /// In zh, this message translates to:
  /// **'设置'**
  String get tabSettings;

  /// No description provided for @syncBadgeLocal.
  ///
  /// In zh, this message translates to:
  /// **'纯本地'**
  String get syncBadgeLocal;

  /// No description provided for @syncBadgeExternal.
  ///
  /// In zh, this message translates to:
  /// **'本地目录'**
  String get syncBadgeExternal;

  /// No description provided for @syncButton.
  ///
  /// In zh, this message translates to:
  /// **'同步'**
  String get syncButton;

  /// No description provided for @syncButtonBusy.
  ///
  /// In zh, this message translates to:
  /// **'同步中...'**
  String get syncButtonBusy;

  /// No description provided for @syncButtonSetup.
  ///
  /// In zh, this message translates to:
  /// **'配置同步'**
  String get syncButtonSetup;

  /// No description provided for @themeInkName.
  ///
  /// In zh, this message translates to:
  /// **'墨 (Ink)'**
  String get themeInkName;

  /// No description provided for @themeInkDesc.
  ///
  /// In zh, this message translates to:
  /// **'深夜深黑与极客冰蓝 · OLED 纯粹夜间沉浸'**
  String get themeInkDesc;

  /// No description provided for @themeFogName.
  ///
  /// In zh, this message translates to:
  /// **'雾 (Fog)'**
  String get themeFogName;

  /// No description provided for @themeFogDesc.
  ///
  /// In zh, this message translates to:
  /// **'柔冷清透浅白与电光蓝 · 日间阅读清爽锐利'**
  String get themeFogDesc;

  /// No description provided for @themePaperName.
  ///
  /// In zh, this message translates to:
  /// **'纸 (Paper)'**
  String get themePaperName;

  /// No description provided for @themePaperDesc.
  ///
  /// In zh, this message translates to:
  /// **'温润宣纸墨韵与松石绿 · 拟物长篇专注阅读'**
  String get themePaperDesc;

  /// No description provided for @themeMossName.
  ///
  /// In zh, this message translates to:
  /// **'苔 (Moss)'**
  String get themeMossName;

  /// No description provided for @themeMossDesc.
  ///
  /// In zh, this message translates to:
  /// **'林间暗苔与青绿微光 · 静谧平和护眼'**
  String get themeMossDesc;

  /// No description provided for @themeGraphiteName.
  ///
  /// In zh, this message translates to:
  /// **'石墨 (Graphite)'**
  String get themeGraphiteName;

  /// No description provided for @themeGraphiteDesc.
  ///
  /// In zh, this message translates to:
  /// **'工业石墨纯黑与暖橙焦点 · 沉稳内敛'**
  String get themeGraphiteDesc;

  /// No description provided for @languageSectionTitle.
  ///
  /// In zh, this message translates to:
  /// **'界面语言'**
  String get languageSectionTitle;

  /// No description provided for @languageSystem.
  ///
  /// In zh, this message translates to:
  /// **'跟随系统'**
  String get languageSystem;

  /// No description provided for @languageSystemDesc.
  ///
  /// In zh, this message translates to:
  /// **'自动匹配设备系统语言（中文 / English）'**
  String get languageSystemDesc;

  /// No description provided for @languageZh.
  ///
  /// In zh, this message translates to:
  /// **'简体中文'**
  String get languageZh;

  /// No description provided for @languageEn.
  ///
  /// In zh, this message translates to:
  /// **'English'**
  String get languageEn;

  /// No description provided for @languageActive.
  ///
  /// In zh, this message translates to:
  /// **'当前'**
  String get languageActive;

  /// No description provided for @dailyHeroTitle.
  ///
  /// In zh, this message translates to:
  /// **'今日速记 · {date} {weekday}'**
  String dailyHeroTitle(String date, String weekday);

  /// No description provided for @dailyHeroSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'点击右侧按钮立即追加灵感便签'**
  String get dailyHeroSubtitle;

  /// No description provided for @dailyHeroAction.
  ///
  /// In zh, this message translates to:
  /// **'速记'**
  String get dailyHeroAction;

  /// No description provided for @weekdayMon.
  ///
  /// In zh, this message translates to:
  /// **'周一'**
  String get weekdayMon;

  /// No description provided for @weekdayTue.
  ///
  /// In zh, this message translates to:
  /// **'周二'**
  String get weekdayTue;

  /// No description provided for @weekdayWed.
  ///
  /// In zh, this message translates to:
  /// **'周三'**
  String get weekdayWed;

  /// No description provided for @weekdayThu.
  ///
  /// In zh, this message translates to:
  /// **'周四'**
  String get weekdayThu;

  /// No description provided for @weekdayFri.
  ///
  /// In zh, this message translates to:
  /// **'周五'**
  String get weekdayFri;

  /// No description provided for @weekdaySat.
  ///
  /// In zh, this message translates to:
  /// **'周六'**
  String get weekdaySat;

  /// No description provided for @weekdaySun.
  ///
  /// In zh, this message translates to:
  /// **'周日'**
  String get weekdaySun;

  /// No description provided for @onboardingSettingsTooltip.
  ///
  /// In zh, this message translates to:
  /// **'外观与设置'**
  String get onboardingSettingsTooltip;

  /// No description provided for @onboardingTitle.
  ///
  /// In zh, this message translates to:
  /// **'选择或建立笔记库'**
  String get onboardingTitle;

  /// No description provided for @onboardingSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'兼容 Obsidian 目录结构与 Markdown 纯文本，完全由你掌控。'**
  String get onboardingSubtitle;

  /// No description provided for @onboardingQrTitle.
  ///
  /// In zh, this message translates to:
  /// **'扫码导入 PC 笔记库'**
  String get onboardingQrTitle;

  /// No description provided for @onboardingQrBadge.
  ///
  /// In zh, this message translates to:
  /// **'跨端同步推荐'**
  String get onboardingQrBadge;

  /// No description provided for @onboardingQrDesc.
  ///
  /// In zh, this message translates to:
  /// **'扫描桌面端「设置 -> 手机扫码同步」二维码，自动配置 S3 / WebDAV 前缀并拉取 PC 端的 Obsidian 笔记库。'**
  String get onboardingQrDesc;

  /// No description provided for @onboardingQrNow.
  ///
  /// In zh, this message translates to:
  /// **'立即扫码'**
  String get onboardingQrNow;

  /// No description provided for @onboardingPasteJson.
  ///
  /// In zh, this message translates to:
  /// **'粘贴 JSON 代码'**
  String get onboardingPasteJson;

  /// No description provided for @onboardingOpenFolderTitle.
  ///
  /// In zh, this message translates to:
  /// **'打开手机现有文件夹'**
  String get onboardingOpenFolderTitle;

  /// No description provided for @onboardingOpenFolderBadge.
  ///
  /// In zh, this message translates to:
  /// **'适配 Obsidian 目录'**
  String get onboardingOpenFolderBadge;

  /// No description provided for @onboardingOpenFolderDesc.
  ///
  /// In zh, this message translates to:
  /// **'直接挂载手机内部存储中的现有 Markdown 笔记目录（如已通过 Syncthing 或其他工具同步的库）。'**
  String get onboardingOpenFolderDesc;

  /// No description provided for @onboardingCreateLocalTitle.
  ///
  /// In zh, this message translates to:
  /// **'新建空白本地笔记库'**
  String get onboardingCreateLocalTitle;

  /// No description provided for @onboardingCreateLocalBadge.
  ///
  /// In zh, this message translates to:
  /// **'纯本地离线'**
  String get onboardingCreateLocalBadge;

  /// No description provided for @onboardingCreateLocalDesc.
  ///
  /// In zh, this message translates to:
  /// **'创建一个干净空白的纯本地笔记库，不写任何示例文档，后续可随时在设置中绑定多库同步。'**
  String get onboardingCreateLocalDesc;

  /// No description provided for @vaultDrawerTooltip.
  ///
  /// In zh, this message translates to:
  /// **'目录侧边栏'**
  String get vaultDrawerTooltip;

  /// No description provided for @vaultSearchHint.
  ///
  /// In zh, this message translates to:
  /// **'搜索笔记标题、路径、正文或 #标签...'**
  String get vaultSearchHint;

  /// No description provided for @vaultClearSearchTooltip.
  ///
  /// In zh, this message translates to:
  /// **'清空搜索'**
  String get vaultClearSearchTooltip;

  /// No description provided for @vaultSectionNotes.
  ///
  /// In zh, this message translates to:
  /// **'笔记列表 ({count} 篇)'**
  String vaultSectionNotes(int count);

  /// No description provided for @vaultViewFolder.
  ///
  /// In zh, this message translates to:
  /// **'文件夹'**
  String get vaultViewFolder;

  /// No description provided for @vaultViewFlat.
  ///
  /// In zh, this message translates to:
  /// **'平铺'**
  String get vaultViewFlat;

  /// No description provided for @vaultEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'当前笔记库为空'**
  String get vaultEmptyTitle;

  /// No description provided for @vaultNoMatchTitle.
  ///
  /// In zh, this message translates to:
  /// **'未找到匹配的笔记'**
  String get vaultNoMatchTitle;

  /// No description provided for @vaultEmptySyncSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'可点击右上角「同步」拉取 PC 笔记，或点击右下角新建笔记'**
  String get vaultEmptySyncSubtitle;

  /// No description provided for @vaultEmptyLocalSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'点击右下角「新建笔记」开始记录'**
  String get vaultEmptyLocalSubtitle;

  /// No description provided for @vaultNoMatchSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'尝试调整搜索关键词或切换其他筛选标签'**
  String get vaultNoMatchSubtitle;

  /// No description provided for @vaultNewNote.
  ///
  /// In zh, this message translates to:
  /// **'新建笔记'**
  String get vaultNewNote;

  /// No description provided for @vaultNewNoteTitleLabel.
  ///
  /// In zh, this message translates to:
  /// **'笔记标题'**
  String get vaultNewNoteTitleLabel;

  /// No description provided for @vaultNewNoteTitleHint.
  ///
  /// In zh, this message translates to:
  /// **'输入笔记标题...'**
  String get vaultNewNoteTitleHint;

  /// No description provided for @vaultFolderEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'当前目录为空'**
  String get vaultFolderEmptyTitle;

  /// No description provided for @vaultFolderEmptySubtitle.
  ///
  /// In zh, this message translates to:
  /// **'该目录暂时没有笔记或已被移动'**
  String get vaultFolderEmptySubtitle;

  /// No description provided for @vaultBackToRoot.
  ///
  /// In zh, this message translates to:
  /// **'返回根目录'**
  String get vaultBackToRoot;

  /// No description provided for @vaultFolderCount.
  ///
  /// In zh, this message translates to:
  /// **'{count} 篇'**
  String vaultFolderCount(int count);

  /// No description provided for @vaultFolderTitleBoth.
  ///
  /// In zh, this message translates to:
  /// **'{name} ({dirs} 文件夹 · {notes} 篇)'**
  String vaultFolderTitleBoth(String name, int dirs, int notes);

  /// No description provided for @vaultFolderTitleDirs.
  ///
  /// In zh, this message translates to:
  /// **'{name} ({dirs} 文件夹)'**
  String vaultFolderTitleDirs(String name, int dirs);

  /// No description provided for @vaultFolderTitleNotes.
  ///
  /// In zh, this message translates to:
  /// **'{name} ({notes} 篇)'**
  String vaultFolderTitleNotes(String name, int notes);

  /// No description provided for @vaultDailyModalTitle.
  ///
  /// In zh, this message translates to:
  /// **'追加今日速记随笔'**
  String get vaultDailyModalTitle;

  /// No description provided for @vaultDailyModalSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'内容将自动附带时间戳写入今日日记'**
  String get vaultDailyModalSubtitle;

  /// No description provided for @vaultDailyModalHint.
  ///
  /// In zh, this message translates to:
  /// **'记录此刻灵感、待办或备忘...'**
  String get vaultDailyModalHint;

  /// No description provided for @vaultDailyModalSubmit.
  ///
  /// In zh, this message translates to:
  /// **'追加到今日笔记'**
  String get vaultDailyModalSubmit;

  /// No description provided for @drawerNoteCount.
  ///
  /// In zh, this message translates to:
  /// **'共 {count} 篇笔记'**
  String drawerNoteCount(int count);

  /// No description provided for @drawerCloseTooltip.
  ///
  /// In zh, this message translates to:
  /// **'关闭侧边栏'**
  String get drawerCloseTooltip;

  /// No description provided for @drawerAllNotes.
  ///
  /// In zh, this message translates to:
  /// **'全部笔记'**
  String get drawerAllNotes;

  /// No description provided for @drawerDirectory.
  ///
  /// In zh, this message translates to:
  /// **'目录结构'**
  String get drawerDirectory;

  /// No description provided for @drawerEmpty.
  ///
  /// In zh, this message translates to:
  /// **'暂无笔记'**
  String get drawerEmpty;

  /// No description provided for @drawerSwitchVault.
  ///
  /// In zh, this message translates to:
  /// **'切换库'**
  String get drawerSwitchVault;

  /// No description provided for @readerNotFoundTitle.
  ///
  /// In zh, this message translates to:
  /// **'笔记不存在'**
  String get readerNotFoundTitle;

  /// No description provided for @readerNotFoundSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'该笔记可能已被移动或删除（{path}）'**
  String readerNotFoundSubtitle(String path);

  /// No description provided for @readerModeRead.
  ///
  /// In zh, this message translates to:
  /// **'阅读'**
  String get readerModeRead;

  /// No description provided for @readerModeEdit.
  ///
  /// In zh, this message translates to:
  /// **'编辑'**
  String get readerModeEdit;

  /// No description provided for @readerAiTooltip.
  ///
  /// In zh, this message translates to:
  /// **'AI 智能润色 / 摘要'**
  String get readerAiTooltip;

  /// No description provided for @readerThemeTooltip.
  ///
  /// In zh, this message translates to:
  /// **'切换墨/雾主题'**
  String get readerThemeTooltip;

  /// No description provided for @readerMoreTooltip.
  ///
  /// In zh, this message translates to:
  /// **'笔记详情与更多操作'**
  String get readerMoreTooltip;

  /// No description provided for @readerMetaLine.
  ///
  /// In zh, this message translates to:
  /// **'{chars} 字符 · 出链 {outlinks} · 反链 {backlinks}'**
  String readerMetaLine(int chars, int outlinks, int backlinks);

  /// No description provided for @readerActionOutline.
  ///
  /// In zh, this message translates to:
  /// **'大纲'**
  String get readerActionOutline;

  /// No description provided for @readerActionLinks.
  ///
  /// In zh, this message translates to:
  /// **'双链'**
  String get readerActionLinks;

  /// No description provided for @readerActionLinksCount.
  ///
  /// In zh, this message translates to:
  /// **'双链 ({count})'**
  String readerActionLinksCount(int count);

  /// No description provided for @readerBookmarkAdded.
  ///
  /// In zh, this message translates to:
  /// **'已加入当前笔记库收藏'**
  String get readerBookmarkAdded;

  /// No description provided for @readerBookmarkRemoved.
  ///
  /// In zh, this message translates to:
  /// **'已从收藏中移除'**
  String get readerBookmarkRemoved;

  /// No description provided for @readerOpenUrlFailed.
  ///
  /// In zh, this message translates to:
  /// **'无法打开外部链接'**
  String get readerOpenUrlFailed;

  /// No description provided for @readerCreateLinkTitle.
  ///
  /// In zh, this message translates to:
  /// **'双链目标尚未创建'**
  String get readerCreateLinkTitle;

  /// No description provided for @readerCreateLinkContent.
  ///
  /// In zh, this message translates to:
  /// **'笔记《{title}》尚未创建，是否立即创建并进入编辑？'**
  String readerCreateLinkContent(String title);

  /// No description provided for @readerCreateLinkAction.
  ///
  /// In zh, this message translates to:
  /// **'创建笔记'**
  String get readerCreateLinkAction;

  /// No description provided for @readerOutlineTitle.
  ///
  /// In zh, this message translates to:
  /// **'文档大纲'**
  String get readerOutlineTitle;

  /// No description provided for @readerOutlineSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'共 {count} 个章节标题，点击快速定位'**
  String readerOutlineSubtitle(int count);

  /// No description provided for @readerOutlineEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'当前笔记暂无各级标题'**
  String get readerOutlineEmptyTitle;

  /// No description provided for @readerOutlineEmptySubtitle.
  ///
  /// In zh, this message translates to:
  /// **'在正文中使用 # 语法添加标题后即可生成大纲'**
  String get readerOutlineEmptySubtitle;

  /// No description provided for @readerLinksTitle.
  ///
  /// In zh, this message translates to:
  /// **'双向链接关联'**
  String get readerLinksTitle;

  /// No description provided for @readerLinksSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'反链 {backlinks} 篇 · 出链 {outlinks} 个'**
  String readerLinksSubtitle(int backlinks, int outlinks);

  /// No description provided for @readerBacklinksHeader.
  ///
  /// In zh, this message translates to:
  /// **'反向链接（引用了当前笔记）'**
  String get readerBacklinksHeader;

  /// No description provided for @readerBacklinksEmpty.
  ///
  /// In zh, this message translates to:
  /// **'暂无其他笔记引用当前文档'**
  String get readerBacklinksEmpty;

  /// No description provided for @readerOutlinksHeader.
  ///
  /// In zh, this message translates to:
  /// **'正向出链（当前笔记指向）'**
  String get readerOutlinksHeader;

  /// No description provided for @readerOutlinksEmpty.
  ///
  /// In zh, this message translates to:
  /// **'当前笔记未包含 [[双链]] 引用'**
  String get readerOutlinksEmpty;

  /// No description provided for @readerMoreTitle.
  ///
  /// In zh, this message translates to:
  /// **'笔记详情与操作'**
  String get readerMoreTitle;

  /// No description provided for @readerStatsHeader.
  ///
  /// In zh, this message translates to:
  /// **'字数统计与元信息'**
  String get readerStatsHeader;

  /// No description provided for @readerStatCharsLabel.
  ///
  /// In zh, this message translates to:
  /// **'总字符 / 有效字符'**
  String get readerStatCharsLabel;

  /// No description provided for @readerStatCharsValue.
  ///
  /// In zh, this message translates to:
  /// **'{total} / {nonSpace} 字'**
  String readerStatCharsValue(int total, int nonSpace);

  /// No description provided for @readerStatLinesLabel.
  ///
  /// In zh, this message translates to:
  /// **'总行数 / 预计阅读'**
  String get readerStatLinesLabel;

  /// No description provided for @readerStatLinesValue.
  ///
  /// In zh, this message translates to:
  /// **'{lines} 行 · 约 {minutes} 分钟'**
  String readerStatLinesValue(int lines, int minutes);

  /// No description provided for @readerStatLinksLabel.
  ///
  /// In zh, this message translates to:
  /// **'双向链接'**
  String get readerStatLinksLabel;

  /// No description provided for @readerStatLinksValue.
  ///
  /// In zh, this message translates to:
  /// **'出链 {outlinks} 个 · 反链 {backlinks} 篇'**
  String readerStatLinksValue(int outlinks, int backlinks);

  /// No description provided for @readerStatModifiedLabel.
  ///
  /// In zh, this message translates to:
  /// **'修改时间'**
  String get readerStatModifiedLabel;

  /// No description provided for @readerStatPathLabel.
  ///
  /// In zh, this message translates to:
  /// **'库内路径'**
  String get readerStatPathLabel;

  /// No description provided for @readerDocActionsHeader.
  ///
  /// In zh, this message translates to:
  /// **'文档操作'**
  String get readerDocActionsHeader;

  /// No description provided for @readerCopyAll.
  ///
  /// In zh, this message translates to:
  /// **'复制全文'**
  String get readerCopyAll;

  /// No description provided for @readerCopyAllDone.
  ///
  /// In zh, this message translates to:
  /// **'已复制 Markdown 全文到剪贴板'**
  String get readerCopyAllDone;

  /// No description provided for @readerExportShare.
  ///
  /// In zh, this message translates to:
  /// **'导出分享'**
  String get readerExportShare;

  /// No description provided for @readerShareFallback.
  ///
  /// In zh, this message translates to:
  /// **'当前环境不支持系统分享，已复制文件路径'**
  String get readerShareFallback;

  /// No description provided for @readerDeleteNote.
  ///
  /// In zh, this message translates to:
  /// **'删除笔记'**
  String get readerDeleteNote;

  /// No description provided for @readerRenameTitle.
  ///
  /// In zh, this message translates to:
  /// **'重命名笔记'**
  String get readerRenameTitle;

  /// No description provided for @readerRenameLabel.
  ///
  /// In zh, this message translates to:
  /// **'新笔记标题'**
  String get readerRenameLabel;

  /// No description provided for @readerRenameHint.
  ///
  /// In zh, this message translates to:
  /// **'输入新的标题...'**
  String get readerRenameHint;

  /// No description provided for @readerRenameDone.
  ///
  /// In zh, this message translates to:
  /// **'已重命名为《{title}》'**
  String readerRenameDone(String title);

  /// No description provided for @readerRenameFailed.
  ///
  /// In zh, this message translates to:
  /// **'重命名失败：可能存在同名文件或标题包含非法字符'**
  String get readerRenameFailed;

  /// No description provided for @readerDeleteConfirm.
  ///
  /// In zh, this message translates to:
  /// **'确定永久删除《{title}》吗？该操作不可撤销。'**
  String readerDeleteConfirm(String title);

  /// No description provided for @readerDeleteAction.
  ///
  /// In zh, this message translates to:
  /// **'确认删除'**
  String get readerDeleteAction;

  /// No description provided for @readerDeleteFailed.
  ///
  /// In zh, this message translates to:
  /// **'删除失败，请检查写入权限'**
  String get readerDeleteFailed;

  /// No description provided for @readerAiEmpty.
  ///
  /// In zh, this message translates to:
  /// **'笔记内容为空，无法处理'**
  String get readerAiEmpty;

  /// No description provided for @readerAiReplaced.
  ///
  /// In zh, this message translates to:
  /// **'已更新笔记内容'**
  String get readerAiReplaced;

  /// No description provided for @readerAiInserted.
  ///
  /// In zh, this message translates to:
  /// **'已插入内容到末尾'**
  String get readerAiInserted;

  /// No description provided for @readerAiSaveFailed.
  ///
  /// In zh, this message translates to:
  /// **'保存更新失败'**
  String get readerAiSaveFailed;

  /// No description provided for @editorSaveFailed.
  ///
  /// In zh, this message translates to:
  /// **'保存失败，请检查写入权限'**
  String get editorSaveFailed;

  /// No description provided for @editorAiEmpty.
  ///
  /// In zh, this message translates to:
  /// **'笔记内容为空，无法润色'**
  String get editorAiEmpty;

  /// No description provided for @editorSaving.
  ///
  /// In zh, this message translates to:
  /// **'保存中'**
  String get editorSaving;

  /// No description provided for @editorDone.
  ///
  /// In zh, this message translates to:
  /// **'完成'**
  String get editorDone;

  /// No description provided for @editorAiPolish.
  ///
  /// In zh, this message translates to:
  /// **'AI 润色'**
  String get editorAiPolish;

  /// No description provided for @editorToolWikilink.
  ///
  /// In zh, this message translates to:
  /// **'双链'**
  String get editorToolWikilink;

  /// No description provided for @editorToolH1.
  ///
  /// In zh, this message translates to:
  /// **'大标题'**
  String get editorToolH1;

  /// No description provided for @editorToolH2.
  ///
  /// In zh, this message translates to:
  /// **'二级标题'**
  String get editorToolH2;

  /// No description provided for @editorToolTodo.
  ///
  /// In zh, this message translates to:
  /// **'待办'**
  String get editorToolTodo;

  /// No description provided for @editorToolBold.
  ///
  /// In zh, this message translates to:
  /// **'粗体'**
  String get editorToolBold;

  /// No description provided for @editorToolCode.
  ///
  /// In zh, this message translates to:
  /// **'代码'**
  String get editorToolCode;

  /// No description provided for @editorToolQuote.
  ///
  /// In zh, this message translates to:
  /// **'> 引用'**
  String get editorToolQuote;

  /// No description provided for @editorToolQuoteTooltip.
  ///
  /// In zh, this message translates to:
  /// **'引用块'**
  String get editorToolQuoteTooltip;

  /// No description provided for @editorBodyHint.
  ///
  /// In zh, this message translates to:
  /// **'开始书写笔记正文 (支持标准 Markdown 及 [[双链]])...'**
  String get editorBodyHint;

  /// No description provided for @inboxSavedStream.
  ///
  /// In zh, this message translates to:
  /// **'已记入随手记'**
  String get inboxSavedStream;

  /// No description provided for @inboxSavedTodo.
  ///
  /// In zh, this message translates to:
  /// **'已添加待办'**
  String get inboxSavedTodo;

  /// No description provided for @inboxSavedDaily.
  ///
  /// In zh, this message translates to:
  /// **'已追加到今日日记'**
  String get inboxSavedDaily;

  /// No description provided for @inboxImageImported.
  ///
  /// In zh, this message translates to:
  /// **'图片已导入随手记'**
  String get inboxImageImported;

  /// No description provided for @inboxEntryRemoved.
  ///
  /// In zh, this message translates to:
  /// **'已移除条目'**
  String get inboxEntryRemoved;

  /// No description provided for @inboxQuickCapture.
  ///
  /// In zh, this message translates to:
  /// **'快速捕捉'**
  String get inboxQuickCapture;

  /// No description provided for @inboxTodayDaily.
  ///
  /// In zh, this message translates to:
  /// **'今日日记'**
  String get inboxTodayDaily;

  /// No description provided for @inboxHintStream.
  ///
  /// In zh, this message translates to:
  /// **'记录此刻想法、摘录或备忘，写入随手记...'**
  String get inboxHintStream;

  /// No description provided for @inboxHintTodo.
  ///
  /// In zh, this message translates to:
  /// **'输入待办事项（将写入 - [ ] ）...'**
  String get inboxHintTodo;

  /// No description provided for @inboxHintDaily.
  ///
  /// In zh, this message translates to:
  /// **'追加到今日日记的时间线...'**
  String get inboxHintDaily;

  /// No description provided for @inboxModeStream.
  ///
  /// In zh, this message translates to:
  /// **'随手记'**
  String get inboxModeStream;

  /// No description provided for @inboxModeTodo.
  ///
  /// In zh, this message translates to:
  /// **'待办'**
  String get inboxModeTodo;

  /// No description provided for @inboxModeDaily.
  ///
  /// In zh, this message translates to:
  /// **'日记'**
  String get inboxModeDaily;

  /// No description provided for @inboxImportImageTooltip.
  ///
  /// In zh, this message translates to:
  /// **'导入图片到随手记'**
  String get inboxImportImageTooltip;

  /// No description provided for @inboxRecord.
  ///
  /// In zh, this message translates to:
  /// **'记录'**
  String get inboxRecord;

  /// No description provided for @inboxTabStreamCount.
  ///
  /// In zh, this message translates to:
  /// **'随手记 ({count})'**
  String inboxTabStreamCount(int count);

  /// No description provided for @inboxTabTodosCount.
  ///
  /// In zh, this message translates to:
  /// **'笔记待办 ({count})'**
  String inboxTabTodosCount(int count);

  /// No description provided for @inboxHideDone.
  ///
  /// In zh, this message translates to:
  /// **'隐藏已完成'**
  String get inboxHideDone;

  /// No description provided for @inboxShowDone.
  ///
  /// In zh, this message translates to:
  /// **'显示已完成'**
  String get inboxShowDone;

  /// No description provided for @inboxEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'暂无随手记'**
  String get inboxEmptyTitle;

  /// No description provided for @inboxEmptySubtitle.
  ///
  /// In zh, this message translates to:
  /// **'上方输入灵感即可写入 {path}，或从其他应用分享图文到这里'**
  String inboxEmptySubtitle(String path);

  /// No description provided for @inboxCopyTooltip.
  ///
  /// In zh, this message translates to:
  /// **'复制内容'**
  String get inboxCopyTooltip;

  /// No description provided for @inboxCopied.
  ///
  /// In zh, this message translates to:
  /// **'已复制随手记内容'**
  String get inboxCopied;

  /// No description provided for @inboxRemoveTooltip.
  ///
  /// In zh, this message translates to:
  /// **'移除条目'**
  String get inboxRemoveTooltip;

  /// No description provided for @inboxTodosEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'没有待处理的笔记待办'**
  String get inboxTodosEmptyTitle;

  /// No description provided for @inboxTodosEmptySubtitle.
  ///
  /// In zh, this message translates to:
  /// **'在随手记、日记或笔记中使用 - [ ] 即可在这里汇总并原地勾选'**
  String get inboxTodosEmptySubtitle;

  /// No description provided for @inboxGroupToday.
  ///
  /// In zh, this message translates to:
  /// **'今日日记'**
  String get inboxGroupToday;

  /// No description provided for @inboxGroupCore.
  ///
  /// In zh, this message translates to:
  /// **'核心目录'**
  String get inboxGroupCore;

  /// No description provided for @inboxGroupNote.
  ///
  /// In zh, this message translates to:
  /// **'笔记'**
  String get inboxGroupNote;

  /// No description provided for @settingsTitle.
  ///
  /// In zh, this message translates to:
  /// **'外观与笔记库设置'**
  String get settingsTitle;

  /// No description provided for @settingsSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'与桌面端共享同一套 SSOT 主题与多库存储配置'**
  String get settingsSubtitle;

  /// No description provided for @settingsThemeSection.
  ///
  /// In zh, this message translates to:
  /// **'主题外观'**
  String get settingsThemeSection;

  /// No description provided for @settingsThemeActive.
  ///
  /// In zh, this message translates to:
  /// **'使用中'**
  String get settingsThemeActive;

  /// No description provided for @settingsVaultsSection.
  ///
  /// In zh, this message translates to:
  /// **'笔记库管理 ({count} 个)'**
  String settingsVaultsSection(int count);

  /// No description provided for @settingsVaultBadge.
  ///
  /// In zh, this message translates to:
  /// **'{badge} · {count} 篇'**
  String settingsVaultBadge(String badge, int count);

  /// No description provided for @settingsVaultNotOpen.
  ///
  /// In zh, this message translates to:
  /// **'未打开'**
  String get settingsVaultNotOpen;

  /// No description provided for @settingsSwitchManage.
  ///
  /// In zh, this message translates to:
  /// **'切换 / 管理'**
  String get settingsSwitchManage;

  /// No description provided for @settingsCopyPath.
  ///
  /// In zh, this message translates to:
  /// **'复制路径'**
  String get settingsCopyPath;

  /// No description provided for @settingsPathCopied.
  ///
  /// In zh, this message translates to:
  /// **'笔记库路径已复制到剪贴板'**
  String get settingsPathCopied;

  /// No description provided for @settingsImportSection.
  ///
  /// In zh, this message translates to:
  /// **'跨端配置导入'**
  String get settingsImportSection;

  /// No description provided for @settingsImportBadge.
  ///
  /// In zh, this message translates to:
  /// **'免手动输入'**
  String get settingsImportBadge;

  /// No description provided for @settingsImportDesc.
  ///
  /// In zh, this message translates to:
  /// **'扫描 PC 端设置弹窗中「手机扫码同步」展示的二维码，自动建立同步笔记库并导入 S3 / WebDAV、Memos 与 AI 配置。'**
  String get settingsImportDesc;

  /// No description provided for @settingsScanImport.
  ///
  /// In zh, this message translates to:
  /// **'扫码导入'**
  String get settingsScanImport;

  /// No description provided for @settingsPasteCode.
  ///
  /// In zh, this message translates to:
  /// **'粘贴代码'**
  String get settingsPasteCode;

  /// No description provided for @settingsImportSummaryNone.
  ///
  /// In zh, this message translates to:
  /// **'已导入配置'**
  String get settingsImportSummaryNone;

  /// No description provided for @settingsImportSummary.
  ///
  /// In zh, this message translates to:
  /// **'当前已配置: {items}'**
  String settingsImportSummary(String items);

  /// No description provided for @settingsSummaryAi.
  ///
  /// In zh, this message translates to:
  /// **'AI ({count} 服务商)'**
  String settingsSummaryAi(int count);

  /// No description provided for @settingsSummaryMemos.
  ///
  /// In zh, this message translates to:
  /// **'Memos (已绑定)'**
  String get settingsSummaryMemos;

  /// No description provided for @settingsAiSection.
  ///
  /// In zh, this message translates to:
  /// **'AI 助手'**
  String get settingsAiSection;

  /// No description provided for @settingsAiDefault.
  ///
  /// In zh, this message translates to:
  /// **'默认服务: {name}'**
  String settingsAiDefault(String name);

  /// No description provided for @settingsAiUnconfigured.
  ///
  /// In zh, this message translates to:
  /// **'未配置 AI 服务商'**
  String get settingsAiUnconfigured;

  /// No description provided for @settingsAiModel.
  ///
  /// In zh, this message translates to:
  /// **'模型: {model}'**
  String settingsAiModel(String model);

  /// No description provided for @settingsAiAddHint.
  ///
  /// In zh, this message translates to:
  /// **'点击右侧以添加 OpenAI 或 Anthropic 服务'**
  String get settingsAiAddHint;

  /// No description provided for @settingsSyncSection.
  ///
  /// In zh, this message translates to:
  /// **'当前库云端同步'**
  String get settingsSyncSection;

  /// No description provided for @settingsSyncS3Bucket.
  ///
  /// In zh, this message translates to:
  /// **'S3 存储桶: {bucket}'**
  String settingsSyncS3Bucket(String bucket);

  /// No description provided for @settingsSyncLocal.
  ///
  /// In zh, this message translates to:
  /// **'当前为纯本地笔记库'**
  String get settingsSyncLocal;

  /// No description provided for @settingsSyncPrefix.
  ///
  /// In zh, this message translates to:
  /// **'前缀: {prefix}'**
  String settingsSyncPrefix(String prefix);

  /// No description provided for @settingsSyncBucketRoot.
  ///
  /// In zh, this message translates to:
  /// **'(桶根目录)'**
  String get settingsSyncBucketRoot;

  /// No description provided for @settingsSyncDavRoot.
  ///
  /// In zh, this message translates to:
  /// **'远端目录: {root}'**
  String settingsSyncDavRoot(String root);

  /// No description provided for @settingsSyncAddHint.
  ///
  /// In zh, this message translates to:
  /// **'可随时绑定 S3 或 WebDAV 实现跨端漫游'**
  String get settingsSyncAddHint;

  /// No description provided for @settingsMemosSection.
  ///
  /// In zh, this message translates to:
  /// **'Memos 速记'**
  String get settingsMemosSection;

  /// No description provided for @settingsMemosEndpoint.
  ///
  /// In zh, this message translates to:
  /// **'端点: {endpoint}'**
  String settingsMemosEndpoint(String endpoint);

  /// No description provided for @settingsMemosUnconfigured.
  ///
  /// In zh, this message translates to:
  /// **'未配置 Memos 服务'**
  String get settingsMemosUnconfigured;

  /// No description provided for @settingsMemosSavedHint.
  ///
  /// In zh, this message translates to:
  /// **'Token 已保存（移动端仅支持配置与测试连接，发布/同步请在桌面端使用）'**
  String get settingsMemosSavedHint;

  /// No description provided for @settingsMemosAddHint.
  ///
  /// In zh, this message translates to:
  /// **'移动端仅支持配置与测试连接，发布/同步请在桌面端使用'**
  String get settingsMemosAddHint;

  /// No description provided for @settingsAboutSection.
  ///
  /// In zh, this message translates to:
  /// **'关于应用'**
  String get settingsAboutSection;

  /// No description provided for @settingsUpdateSection.
  ///
  /// In zh, this message translates to:
  /// **'版本与更新'**
  String get settingsUpdateSection;

  /// No description provided for @settingsVersionFoss.
  ///
  /// In zh, this message translates to:
  /// **'当前版本: v{version} (FOSS)'**
  String settingsVersionFoss(String version);

  /// No description provided for @settingsVersion.
  ///
  /// In zh, this message translates to:
  /// **'当前版本: v{version}'**
  String settingsVersion(String version);

  /// No description provided for @settingsOpenReleases.
  ///
  /// In zh, this message translates to:
  /// **'开源发布页'**
  String get settingsOpenReleases;

  /// No description provided for @settingsCheckingUpdate.
  ///
  /// In zh, this message translates to:
  /// **'检查中...'**
  String get settingsCheckingUpdate;

  /// No description provided for @settingsCheckUpdate.
  ///
  /// In zh, this message translates to:
  /// **'检查更新'**
  String get settingsCheckUpdate;

  /// No description provided for @settingsReleaseLinkCopied.
  ///
  /// In zh, this message translates to:
  /// **'已复制发布页链接至剪贴板，请在浏览器中打开'**
  String get settingsReleaseLinkCopied;

  /// No description provided for @settingsAlreadyLatest.
  ///
  /// In zh, this message translates to:
  /// **'当前已是最新版本 v{version}'**
  String settingsAlreadyLatest(String version);

  /// No description provided for @settingsCheckUpdateFailed.
  ///
  /// In zh, this message translates to:
  /// **'检查更新失败: {error}'**
  String settingsCheckUpdateFailed(String error);

  /// No description provided for @settingsOpenInBrowser.
  ///
  /// In zh, this message translates to:
  /// **'前往网页查看'**
  String get settingsOpenInBrowser;

  /// No description provided for @vaultSwitcherTitle.
  ///
  /// In zh, this message translates to:
  /// **'笔记库切换与管理'**
  String get vaultSwitcherTitle;

  /// No description provided for @vaultSwitcherSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'支持纯本地目录、外部 Obsidian 文件夹与多 S3 前缀隔离'**
  String get vaultSwitcherSubtitle;

  /// No description provided for @vaultSwitcherEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'尚未添加笔记库'**
  String get vaultSwitcherEmptyTitle;

  /// No description provided for @vaultSwitcherEmptySubtitle.
  ///
  /// In zh, this message translates to:
  /// **'请使用下方入口新建、打开或扫码导入'**
  String get vaultSwitcherEmptySubtitle;

  /// No description provided for @vaultSwitcherAddHeader.
  ///
  /// In zh, this message translates to:
  /// **'添加笔记库'**
  String get vaultSwitcherAddHeader;

  /// No description provided for @vaultSwitcherOpenFolder.
  ///
  /// In zh, this message translates to:
  /// **'打开文件夹'**
  String get vaultSwitcherOpenFolder;

  /// No description provided for @vaultSwitcherNewLocal.
  ///
  /// In zh, this message translates to:
  /// **'新建空白库'**
  String get vaultSwitcherNewLocal;

  /// No description provided for @vaultSwitcherRemoveTooltip.
  ///
  /// In zh, this message translates to:
  /// **'从列表移除'**
  String get vaultSwitcherRemoveTooltip;

  /// No description provided for @vaultSwitcherRemoveTitle.
  ///
  /// In zh, this message translates to:
  /// **'移除笔记库'**
  String get vaultSwitcherRemoveTitle;

  /// No description provided for @vaultSwitcherRemoveContent.
  ///
  /// In zh, this message translates to:
  /// **'确认从列表移除笔记库「{name}」？手机硬盘中的原有文件夹与 Markdown 文件不会被删除。'**
  String vaultSwitcherRemoveContent(String name);

  /// No description provided for @vaultSwitcherRemoveAction.
  ///
  /// In zh, this message translates to:
  /// **'仅从列表移除'**
  String get vaultSwitcherRemoveAction;

  /// No description provided for @vaultActionDefaultName.
  ///
  /// In zh, this message translates to:
  /// **'我的笔记'**
  String get vaultActionDefaultName;

  /// No description provided for @vaultActionCreateTitle.
  ///
  /// In zh, this message translates to:
  /// **'新建纯本地笔记库'**
  String get vaultActionCreateTitle;

  /// No description provided for @vaultActionCreateLabel.
  ///
  /// In zh, this message translates to:
  /// **'笔记库名称'**
  String get vaultActionCreateLabel;

  /// No description provided for @vaultActionCreateHint.
  ///
  /// In zh, this message translates to:
  /// **'例如：个人知识库、工作随记...'**
  String get vaultActionCreateHint;

  /// No description provided for @vaultActionCreateDesc.
  ///
  /// In zh, this message translates to:
  /// **'将创建空白纯本地目录，不写入任何示例笔记，后续随时可在设置中绑定 S3 / WebDAV 同步。'**
  String get vaultActionCreateDesc;

  /// No description provided for @vaultActionCreated.
  ///
  /// In zh, this message translates to:
  /// **'已创建纯本地笔记库「{name}」'**
  String vaultActionCreated(String name);

  /// No description provided for @vaultActionPermTitle.
  ///
  /// In zh, this message translates to:
  /// **'需要文件访问权限'**
  String get vaultActionPermTitle;

  /// No description provided for @vaultActionPermContent.
  ///
  /// In zh, this message translates to:
  /// **'打开手机本地的 Obsidian 文件夹需要授予「所有文件访问」权限，授权后才能直接读写目录中的 Markdown 与附件。'**
  String get vaultActionPermContent;

  /// No description provided for @vaultActionPermGrant.
  ///
  /// In zh, this message translates to:
  /// **'前往授权'**
  String get vaultActionPermGrant;

  /// No description provided for @vaultActionPermDenied.
  ///
  /// In zh, this message translates to:
  /// **'未获得存储访问权限，无法打开外部文件夹'**
  String get vaultActionPermDenied;

  /// No description provided for @vaultActionOpened.
  ///
  /// In zh, this message translates to:
  /// **'已打开目录「{name}」，共索引 {count} 篇笔记'**
  String vaultActionOpened(String name, int count);

  /// No description provided for @vaultActionManualPathTitle.
  ///
  /// In zh, this message translates to:
  /// **'指定笔记库文件夹路径'**
  String get vaultActionManualPathTitle;

  /// No description provided for @vaultActionManualPathLabel.
  ///
  /// In zh, this message translates to:
  /// **'文件夹绝对路径'**
  String get vaultActionManualPathLabel;

  /// No description provided for @vaultActionManualPathHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: /storage/emulated/0/Documents/Obsidian'**
  String get vaultActionManualPathHint;

  /// No description provided for @vaultActionManualPathOpen.
  ///
  /// In zh, this message translates to:
  /// **'打开目录'**
  String get vaultActionManualPathOpen;

  /// No description provided for @vaultActionInvalidConfig.
  ///
  /// In zh, this message translates to:
  /// **'未识别到有效的霁月配置代码'**
  String get vaultActionInvalidConfig;

  /// No description provided for @vaultActionParseFailed.
  ///
  /// In zh, this message translates to:
  /// **'配置代码解析失败: {error}'**
  String vaultActionParseFailed(String error);

  /// No description provided for @vaultActionImportTitle.
  ///
  /// In zh, this message translates to:
  /// **'确认导入 PC 端配置'**
  String get vaultActionImportTitle;

  /// No description provided for @vaultActionImportSubtitleSync.
  ///
  /// In zh, this message translates to:
  /// **'包含存储同步配置，可一键建库并同步 PC 笔记'**
  String get vaultActionImportSubtitleSync;

  /// No description provided for @vaultActionImportSubtitlePlain.
  ///
  /// In zh, this message translates to:
  /// **'包含跨端服务配置'**
  String get vaultActionImportSubtitlePlain;

  /// No description provided for @vaultActionImportModeNew.
  ///
  /// In zh, this message translates to:
  /// **'新建同步笔记库'**
  String get vaultActionImportModeNew;

  /// No description provided for @vaultActionImportModeCurrent.
  ///
  /// In zh, this message translates to:
  /// **'应用到当前库'**
  String get vaultActionImportModeCurrent;

  /// No description provided for @vaultActionImportNameLabel.
  ///
  /// In zh, this message translates to:
  /// **'新建笔记库名称'**
  String get vaultActionImportNameLabel;

  /// No description provided for @vaultActionImportNameHint.
  ///
  /// In zh, this message translates to:
  /// **'默认与 PC 端笔记库同名'**
  String get vaultActionImportNameHint;

  /// No description provided for @vaultActionImportS3Header.
  ///
  /// In zh, this message translates to:
  /// **'S3 云端存储配置'**
  String get vaultActionImportS3Header;

  /// No description provided for @vaultActionImportBucket.
  ///
  /// In zh, this message translates to:
  /// **'存储桶: {bucket}'**
  String vaultActionImportBucket(String bucket);

  /// No description provided for @vaultActionImportEndpoint.
  ///
  /// In zh, this message translates to:
  /// **'端点: {endpoint}'**
  String vaultActionImportEndpoint(String endpoint);

  /// No description provided for @vaultActionImportPrefix.
  ///
  /// In zh, this message translates to:
  /// **'路径前缀: {prefix}'**
  String vaultActionImportPrefix(String prefix);

  /// No description provided for @vaultActionImportDavHeader.
  ///
  /// In zh, this message translates to:
  /// **'WebDAV 同步配置'**
  String get vaultActionImportDavHeader;

  /// No description provided for @vaultActionImportDavRoot.
  ///
  /// In zh, this message translates to:
  /// **'远端路径: {root}'**
  String vaultActionImportDavRoot(String root);

  /// No description provided for @vaultActionImportPullTitle.
  ///
  /// In zh, this message translates to:
  /// **'导入后立即从云端同步'**
  String get vaultActionImportPullTitle;

  /// No description provided for @vaultActionImportPullSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'自动拉取 PC 端笔记目录与 Markdown 文件'**
  String get vaultActionImportPullSubtitle;

  /// No description provided for @vaultActionImportAiHeader.
  ///
  /// In zh, this message translates to:
  /// **'AI 助手配置 ({count} 个服务商)'**
  String vaultActionImportAiHeader(int count);

  /// No description provided for @vaultActionImportMemosHeader.
  ///
  /// In zh, this message translates to:
  /// **'Memos 备忘录配置'**
  String get vaultActionImportMemosHeader;

  /// No description provided for @vaultActionImportMemosEndpoint.
  ///
  /// In zh, this message translates to:
  /// **'服务端点: {endpoint}'**
  String vaultActionImportMemosEndpoint(String endpoint);

  /// No description provided for @vaultActionImportMemosToken.
  ///
  /// In zh, this message translates to:
  /// **'访问密钥: 已包含凭据'**
  String get vaultActionImportMemosToken;

  /// No description provided for @vaultActionImporting.
  ///
  /// In zh, this message translates to:
  /// **'正在应用...'**
  String get vaultActionImporting;

  /// No description provided for @vaultActionImportConfirm.
  ///
  /// In zh, this message translates to:
  /// **'确认导入'**
  String get vaultActionImportConfirm;

  /// No description provided for @vaultActionImportDone.
  ///
  /// In zh, this message translates to:
  /// **'PC 端配置已导入并生效'**
  String get vaultActionImportDone;

  /// No description provided for @vaultActionImportSyncFailed.
  ///
  /// In zh, this message translates to:
  /// **'库已配置，但首次拉取未成功：{message}'**
  String vaultActionImportSyncFailed(String message);

  /// No description provided for @shareSavedFiles.
  ///
  /// In zh, this message translates to:
  /// **'已将 {count} 个分享文件存入随手记与附件目录'**
  String shareSavedFiles(int count);

  /// No description provided for @shareImportFilesFailed.
  ///
  /// In zh, this message translates to:
  /// **'导入分享文件失败'**
  String get shareImportFilesFailed;

  /// No description provided for @shareTargetTodo.
  ///
  /// In zh, this message translates to:
  /// **'笔记待办'**
  String get shareTargetTodo;

  /// No description provided for @shareSavedTo.
  ///
  /// In zh, this message translates to:
  /// **'已将分享内容存入{target}'**
  String shareSavedTo(String target);

  /// No description provided for @shareTitleFiles.
  ///
  /// In zh, this message translates to:
  /// **'导入分享的文件到随手记'**
  String get shareTitleFiles;

  /// No description provided for @shareTitleText.
  ///
  /// In zh, this message translates to:
  /// **'收集分享内容到霁月'**
  String get shareTitleText;

  /// No description provided for @shareSubtitleFiles.
  ///
  /// In zh, this message translates to:
  /// **'共 {count} 个文件，将保存至笔记库附件目录并写入随手记'**
  String shareSubtitleFiles(int count);

  /// No description provided for @shareSubtitleText.
  ///
  /// In zh, this message translates to:
  /// **'可编辑内容后存入随手记、笔记待办或今日日记'**
  String get shareSubtitleText;

  /// No description provided for @shareLabelFilesNote.
  ///
  /// In zh, this message translates to:
  /// **'附带说明（可选）'**
  String get shareLabelFilesNote;

  /// No description provided for @shareLabelText.
  ///
  /// In zh, this message translates to:
  /// **'内容'**
  String get shareLabelText;

  /// No description provided for @shareHintFilesNote.
  ///
  /// In zh, this message translates to:
  /// **'为导入的附件添加一条随手记说明...'**
  String get shareHintFilesNote;

  /// No description provided for @shareHintText.
  ///
  /// In zh, this message translates to:
  /// **'分享文本内容...'**
  String get shareHintText;

  /// No description provided for @shareSubmitFiles.
  ///
  /// In zh, this message translates to:
  /// **'导入并记录'**
  String get shareSubmitFiles;

  /// No description provided for @shareSubmitText.
  ///
  /// In zh, this message translates to:
  /// **'存入笔记库'**
  String get shareSubmitText;

  /// No description provided for @s3Title.
  ///
  /// In zh, this message translates to:
  /// **'笔记库同步设置'**
  String get s3Title;

  /// No description provided for @s3Subtitle.
  ///
  /// In zh, this message translates to:
  /// **'当前库：{name}（多库按前缀独立隔离）'**
  String s3Subtitle(String name);

  /// No description provided for @s3TabS3.
  ///
  /// In zh, this message translates to:
  /// **'S3 对象存储'**
  String get s3TabS3;

  /// No description provided for @s3EndpointLabel.
  ///
  /// In zh, this message translates to:
  /// **'S3 服务端点 (Endpoint URL)'**
  String get s3EndpointLabel;

  /// No description provided for @s3EndpointHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: https://s3.init.cool 或 R2 端点'**
  String get s3EndpointHint;

  /// No description provided for @s3BucketLabel.
  ///
  /// In zh, this message translates to:
  /// **'存储桶 (Bucket)'**
  String get s3BucketLabel;

  /// No description provided for @s3BucketHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: jiyue'**
  String get s3BucketHint;

  /// No description provided for @s3RegionLabel.
  ///
  /// In zh, this message translates to:
  /// **'区域 (Region)'**
  String get s3RegionLabel;

  /// No description provided for @s3AccessKeyLabel.
  ///
  /// In zh, this message translates to:
  /// **'Access Key ID'**
  String get s3AccessKeyLabel;

  /// No description provided for @s3AccessKeyHint.
  ///
  /// In zh, this message translates to:
  /// **'输入 S3 访问密钥 ID'**
  String get s3AccessKeyHint;

  /// No description provided for @s3SecretKeyLabel.
  ///
  /// In zh, this message translates to:
  /// **'Secret Access Key'**
  String get s3SecretKeyLabel;

  /// No description provided for @s3SecretKeyHint.
  ///
  /// In zh, this message translates to:
  /// **'输入 S3 私有访问密钥'**
  String get s3SecretKeyHint;

  /// No description provided for @s3PrefixLabel.
  ///
  /// In zh, this message translates to:
  /// **'路径前缀 (Root Prefix, 用于多库隔离)'**
  String get s3PrefixLabel;

  /// No description provided for @s3PrefixHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: jiyue/MyObsidian/ (需与 PC 端一致)'**
  String get s3PrefixHint;

  /// No description provided for @s3PathStyleTitle.
  ///
  /// In zh, this message translates to:
  /// **'路径寻址模式 (Path-Style)'**
  String get s3PathStyleTitle;

  /// No description provided for @s3PathStyleSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'适用于 MinIO、RustFS 与私有 S3 服务'**
  String get s3PathStyleSubtitle;

  /// No description provided for @s3DavEndpointLabel.
  ///
  /// In zh, this message translates to:
  /// **'WebDAV 服务端点 (Endpoint URL)'**
  String get s3DavEndpointLabel;

  /// No description provided for @s3DavEndpointHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: https://dav.jianguoyun.com/dav/'**
  String get s3DavEndpointHint;

  /// No description provided for @s3DavUserLabel.
  ///
  /// In zh, this message translates to:
  /// **'用户名'**
  String get s3DavUserLabel;

  /// No description provided for @s3DavUserHint.
  ///
  /// In zh, this message translates to:
  /// **'输入 WebDAV 登录账号'**
  String get s3DavUserHint;

  /// No description provided for @s3DavPassLabel.
  ///
  /// In zh, this message translates to:
  /// **'应用密码 / Token'**
  String get s3DavPassLabel;

  /// No description provided for @s3DavPassHint.
  ///
  /// In zh, this message translates to:
  /// **'输入 WebDAV 授权密码'**
  String get s3DavPassHint;

  /// No description provided for @s3DavRootLabel.
  ///
  /// In zh, this message translates to:
  /// **'远端目录路径 (Root)'**
  String get s3DavRootLabel;

  /// No description provided for @s3DavRootHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: jiyue/MyObsidian/'**
  String get s3DavRootHint;

  /// No description provided for @s3NeedFields.
  ///
  /// In zh, this message translates to:
  /// **'请先填写 S3 端点 URL 与存储桶名称'**
  String get s3NeedFields;

  /// No description provided for @s3NeedDavEndpoint.
  ///
  /// In zh, this message translates to:
  /// **'请先填写 WebDAV 服务端点 URL'**
  String get s3NeedDavEndpoint;

  /// No description provided for @s3TestingMsg.
  ///
  /// In zh, this message translates to:
  /// **'正在通过 Rust 引擎校验可达性、列举与写入权限...'**
  String get s3TestingMsg;

  /// No description provided for @s3TestOk.
  ///
  /// In zh, this message translates to:
  /// **'连接校验通过（可读可写）'**
  String get s3TestOk;

  /// No description provided for @s3TestFailed.
  ///
  /// In zh, this message translates to:
  /// **'连接校验失败'**
  String get s3TestFailed;

  /// No description provided for @s3SaveMissing.
  ///
  /// In zh, this message translates to:
  /// **'S3 存储桶端点与名称不可为空'**
  String get s3SaveMissing;

  /// No description provided for @s3SaveDone.
  ///
  /// In zh, this message translates to:
  /// **'已为当前笔记库保存 S3 同步配置'**
  String get s3SaveDone;

  /// No description provided for @s3DavSaveMissing.
  ///
  /// In zh, this message translates to:
  /// **'WebDAV 服务端点不可为空'**
  String get s3DavSaveMissing;

  /// No description provided for @s3DavSaveDone.
  ///
  /// In zh, this message translates to:
  /// **'已为当前笔记库保存 WebDAV 同步配置'**
  String get s3DavSaveDone;

  /// No description provided for @s3UnbindDone.
  ///
  /// In zh, this message translates to:
  /// **'已解绑远端同步，笔记库已转为纯本地模式'**
  String get s3UnbindDone;

  /// No description provided for @s3TestingBtn.
  ///
  /// In zh, this message translates to:
  /// **'校验中...'**
  String get s3TestingBtn;

  /// No description provided for @s3TestBtn.
  ///
  /// In zh, this message translates to:
  /// **'测试连通性'**
  String get s3TestBtn;

  /// No description provided for @s3UnbindBtn.
  ///
  /// In zh, this message translates to:
  /// **'解除云端同步绑定（保留本地笔记）'**
  String get s3UnbindBtn;

  /// No description provided for @memosTitle.
  ///
  /// In zh, this message translates to:
  /// **'Memos 备忘录服务配置'**
  String get memosTitle;

  /// No description provided for @memosSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'绑定私有部署或云端 Memos 实例'**
  String get memosSubtitle;

  /// No description provided for @memosEndpointLabel.
  ///
  /// In zh, this message translates to:
  /// **'Memos 服务端点 (Endpoint URL)'**
  String get memosEndpointLabel;

  /// No description provided for @memosEndpointHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: https://memo.init.cool'**
  String get memosEndpointHint;

  /// No description provided for @memosTokenLabel.
  ///
  /// In zh, this message translates to:
  /// **'Access Token (个人访问令牌)'**
  String get memosTokenLabel;

  /// No description provided for @memosTokenHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: memos_pat_xxx'**
  String get memosTokenHint;

  /// No description provided for @memosNeedEndpoint.
  ///
  /// In zh, this message translates to:
  /// **'请先填写 Memos 服务地址'**
  String get memosNeedEndpoint;

  /// No description provided for @memosConnecting.
  ///
  /// In zh, this message translates to:
  /// **'正在连接 Memos 服务...'**
  String get memosConnecting;

  /// No description provided for @memosTestOk.
  ///
  /// In zh, this message translates to:
  /// **'Memos 服务响应正常 ({ms}ms, HTTP {status})'**
  String memosTestOk(int ms, int status);

  /// No description provided for @memosTestFailed.
  ///
  /// In zh, this message translates to:
  /// **'连接 Memos 失败: {error}'**
  String memosTestFailed(String error);

  /// No description provided for @memosSaveMissing.
  ///
  /// In zh, this message translates to:
  /// **'服务地址不可为空'**
  String get memosSaveMissing;

  /// No description provided for @memosSaveDone.
  ///
  /// In zh, this message translates to:
  /// **'Memos 备忘录配置已保存'**
  String get memosSaveDone;

  /// No description provided for @aiTitle.
  ///
  /// In zh, this message translates to:
  /// **'AI 助手与服务商管理'**
  String get aiTitle;

  /// No description provided for @aiSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'配置 OpenAI 兼容或 Anthropic 模型服务并测试连通性'**
  String get aiSubtitle;

  /// No description provided for @aiEnableTitle.
  ///
  /// In zh, this message translates to:
  /// **'开启 AI 智能润色与提炼'**
  String get aiEnableTitle;

  /// No description provided for @aiEnableSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'在阅读器与编辑器中提供多风格润色及摘要提炼'**
  String get aiEnableSubtitle;

  /// No description provided for @aiConfiguredHeader.
  ///
  /// In zh, this message translates to:
  /// **'已配置服务商 ({count})'**
  String aiConfiguredHeader(int count);

  /// No description provided for @aiAddProvider.
  ///
  /// In zh, this message translates to:
  /// **'新增服务商'**
  String get aiAddProvider;

  /// No description provided for @aiEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'尚未配置 AI 服务商'**
  String get aiEmptyTitle;

  /// No description provided for @aiEmptySubtitle.
  ///
  /// In zh, this message translates to:
  /// **'点击右上角「新增服务商」或通过扫描 PC 端二维码一键导入'**
  String get aiEmptySubtitle;

  /// No description provided for @aiCurrentDefault.
  ///
  /// In zh, this message translates to:
  /// **'当前默认'**
  String get aiCurrentDefault;

  /// No description provided for @aiEditTooltip.
  ///
  /// In zh, this message translates to:
  /// **'编辑服务商'**
  String get aiEditTooltip;

  /// No description provided for @aiDeleteTooltip.
  ///
  /// In zh, this message translates to:
  /// **'删除服务商'**
  String get aiDeleteTooltip;

  /// No description provided for @aiKeySet.
  ///
  /// In zh, this message translates to:
  /// **'密钥状态: 已配置'**
  String get aiKeySet;

  /// No description provided for @aiKeyUnset.
  ///
  /// In zh, this message translates to:
  /// **'密钥状态: 未配置 API Key'**
  String get aiKeyUnset;

  /// No description provided for @aiSetDefault.
  ///
  /// In zh, this message translates to:
  /// **'设为默认模型'**
  String get aiSetDefault;

  /// No description provided for @aiDefaultModel.
  ///
  /// In zh, this message translates to:
  /// **'默认对话模型'**
  String get aiDefaultModel;

  /// No description provided for @aiSaveApply.
  ///
  /// In zh, this message translates to:
  /// **'保存并应用 AI 设置'**
  String get aiSaveApply;

  /// No description provided for @aiSaved.
  ///
  /// In zh, this message translates to:
  /// **'AI 配置已成功保存'**
  String get aiSaved;

  /// No description provided for @aiProbing.
  ///
  /// In zh, this message translates to:
  /// **'正在探测 {name} 连接...'**
  String aiProbing(String name);

  /// No description provided for @aiProbeOk.
  ///
  /// In zh, this message translates to:
  /// **'连接成功 ({ms}ms) · 模型 {model} 响应正常'**
  String aiProbeOk(int ms, String model);

  /// No description provided for @aiProbeFailed.
  ///
  /// In zh, this message translates to:
  /// **'连接测试失败: {error}'**
  String aiProbeFailed(String error);

  /// No description provided for @aiDialogAddTitle.
  ///
  /// In zh, this message translates to:
  /// **'添加 AI 服务商'**
  String get aiDialogAddTitle;

  /// No description provided for @aiDialogEditTitle.
  ///
  /// In zh, this message translates to:
  /// **'编辑服务商「{name}」'**
  String aiDialogEditTitle(String name);

  /// No description provided for @aiFieldNameLabel.
  ///
  /// In zh, this message translates to:
  /// **'服务商名称'**
  String get aiFieldNameLabel;

  /// No description provided for @aiFieldNameHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: Init AI / DeepSeek / 本地 Ollama'**
  String get aiFieldNameHint;

  /// No description provided for @aiFieldProtocolLabel.
  ///
  /// In zh, this message translates to:
  /// **'接口协议'**
  String get aiFieldProtocolLabel;

  /// No description provided for @aiProtocolOpenAi.
  ///
  /// In zh, this message translates to:
  /// **'OpenAI 兼容'**
  String get aiProtocolOpenAi;

  /// No description provided for @aiProtocolAnthropic.
  ///
  /// In zh, this message translates to:
  /// **'Anthropic (Claude)'**
  String get aiProtocolAnthropic;

  /// No description provided for @aiFieldBaseUrlLabel.
  ///
  /// In zh, this message translates to:
  /// **'接口端点 (Base URL)'**
  String get aiFieldBaseUrlLabel;

  /// No description provided for @aiFieldBaseUrlHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: https://api.ai.init.cool'**
  String get aiFieldBaseUrlHint;

  /// No description provided for @aiFieldModelHint.
  ///
  /// In zh, this message translates to:
  /// **'例如: deepseek-flash-eco / deepseek-chat'**
  String get aiFieldModelHint;

  /// No description provided for @aiFieldApiKeyLabel.
  ///
  /// In zh, this message translates to:
  /// **'API 密钥 (API Key)'**
  String get aiFieldApiKeyLabel;

  /// No description provided for @aiFieldApiKeyHint.
  ///
  /// In zh, this message translates to:
  /// **'输入该服务商的 API Key'**
  String get aiFieldApiKeyHint;

  /// No description provided for @aiTestModelHeader.
  ///
  /// In zh, this message translates to:
  /// **'指定测试模型与连通性'**
  String get aiTestModelHeader;

  /// No description provided for @aiTestModelHint.
  ///
  /// In zh, this message translates to:
  /// **'测试用指定模型 (留空默认使用上方对话模型)'**
  String get aiTestModelHint;

  /// No description provided for @aiProbingBtn.
  ///
  /// In zh, this message translates to:
  /// **'探测中...'**
  String get aiProbingBtn;

  /// No description provided for @aiNeedBaseUrl.
  ///
  /// In zh, this message translates to:
  /// **'请先填写接口端点'**
  String get aiNeedBaseUrl;

  /// No description provided for @aiDialogTesting.
  ///
  /// In zh, this message translates to:
  /// **'正在测试连接中...'**
  String get aiDialogTesting;

  /// No description provided for @aiDialogTestOk.
  ///
  /// In zh, this message translates to:
  /// **'连接成功 ({ms}ms) · 模型 {model}'**
  String aiDialogTestOk(int ms, String model);

  /// No description provided for @aiDialogTestFailed.
  ///
  /// In zh, this message translates to:
  /// **'失败: {error}'**
  String aiDialogTestFailed(String error);

  /// No description provided for @aiSaveProvider.
  ///
  /// In zh, this message translates to:
  /// **'保存服务商'**
  String get aiSaveProvider;

  /// No description provided for @aiSaveProviderMissing.
  ///
  /// In zh, this message translates to:
  /// **'请填写完整的服务商名称、端点及默认模型'**
  String get aiSaveProviderMissing;

  /// No description provided for @polishStyleSmart.
  ///
  /// In zh, this message translates to:
  /// **'智能润色'**
  String get polishStyleSmart;

  /// No description provided for @polishStyleProfessional.
  ///
  /// In zh, this message translates to:
  /// **'学术专业'**
  String get polishStyleProfessional;

  /// No description provided for @polishStyleCasual.
  ///
  /// In zh, this message translates to:
  /// **'生动通俗'**
  String get polishStyleCasual;

  /// No description provided for @polishStyleSummarize.
  ///
  /// In zh, this message translates to:
  /// **'提炼摘要'**
  String get polishStyleSummarize;

  /// No description provided for @polishTitle.
  ///
  /// In zh, this message translates to:
  /// **'AI 智能润色'**
  String get polishTitle;

  /// No description provided for @polishEmptyInput.
  ///
  /// In zh, this message translates to:
  /// **'请先提供需要润色或总结的文本'**
  String get polishEmptyInput;

  /// No description provided for @polishCopied.
  ///
  /// In zh, this message translates to:
  /// **'已复制润色内容到剪贴板'**
  String get polishCopied;

  /// No description provided for @polishNoProviderTitle.
  ///
  /// In zh, this message translates to:
  /// **'未检测到已配置的 AI 服务商'**
  String get polishNoProviderTitle;

  /// No description provided for @polishNoProviderSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'请在设置中配置服务商，或使用「扫码导入」同步 PC 端配置'**
  String get polishNoProviderSubtitle;

  /// No description provided for @polishInsertBelow.
  ///
  /// In zh, this message translates to:
  /// **'插入下方'**
  String get polishInsertBelow;

  /// No description provided for @polishReplace.
  ///
  /// In zh, this message translates to:
  /// **'替换原内容'**
  String get polishReplace;

  /// No description provided for @polishGenerating.
  ///
  /// In zh, this message translates to:
  /// **'正在使用 {style} 模式生成，请稍候...'**
  String polishGenerating(String style);

  /// No description provided for @polishReshaping.
  ///
  /// In zh, this message translates to:
  /// **'正在以「{style}」风格重塑文本...'**
  String polishReshaping(String style);

  /// No description provided for @polishFailedTitle.
  ///
  /// In zh, this message translates to:
  /// **'润色请求失败'**
  String get polishFailedTitle;

  /// No description provided for @polishIdleHint.
  ///
  /// In zh, this message translates to:
  /// **'选择上方风格后开始润色'**
  String get polishIdleHint;

  /// No description provided for @qrNoCamera.
  ///
  /// In zh, this message translates to:
  /// **'未检测到可用摄像头，可改用相册图片或粘贴代码导入'**
  String get qrNoCamera;

  /// No description provided for @qrCameraInitFailed.
  ///
  /// In zh, this message translates to:
  /// **'摄像头初始化失败：{error}'**
  String qrCameraInitFailed(String error);

  /// No description provided for @qrPreviewFailed.
  ///
  /// In zh, this message translates to:
  /// **'无法开启相机预览：{error}'**
  String qrPreviewFailed(String error);

  /// No description provided for @qrNotFoundInImage.
  ///
  /// In zh, this message translates to:
  /// **'未能在所选图片中识别到有效二维码'**
  String get qrNotFoundInImage;

  /// No description provided for @qrReadImageFailed.
  ///
  /// In zh, this message translates to:
  /// **'读取二维码图片失败：{error}'**
  String qrReadImageFailed(String error);

  /// No description provided for @qrTitle.
  ///
  /// In zh, this message translates to:
  /// **'扫描电脑配置二维码'**
  String get qrTitle;

  /// No description provided for @qrTorchTooltip.
  ///
  /// In zh, this message translates to:
  /// **'补光灯'**
  String get qrTorchTooltip;

  /// No description provided for @qrSwitchCameraTooltip.
  ///
  /// In zh, this message translates to:
  /// **'切换摄像头'**
  String get qrSwitchCameraTooltip;

  /// No description provided for @qrUnavailableTitle.
  ///
  /// In zh, this message translates to:
  /// **'相机不可用'**
  String get qrUnavailableTitle;

  /// No description provided for @qrUnavailableSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'请通过下方从相册选图或剪贴板导入'**
  String get qrUnavailableSubtitle;

  /// No description provided for @qrGuide.
  ///
  /// In zh, this message translates to:
  /// **'将取景框对准 PC 端「设置 -> 手机扫码同步」二维码'**
  String get qrGuide;

  /// No description provided for @qrScanningImage.
  ///
  /// In zh, this message translates to:
  /// **'识别中...'**
  String get qrScanningImage;

  /// No description provided for @qrPickGallery.
  ///
  /// In zh, this message translates to:
  /// **'相册二维码'**
  String get qrPickGallery;

  /// No description provided for @qrPasteConfig.
  ///
  /// In zh, this message translates to:
  /// **'粘贴配置代码'**
  String get qrPasteConfig;

  /// No description provided for @updateCopyNotice.
  ///
  /// In zh, this message translates to:
  /// **'未能直接打开浏览器，已将下载链接复制到剪贴板。'**
  String get updateCopyNotice;

  /// No description provided for @updateReleaseLinkCopied.
  ///
  /// In zh, this message translates to:
  /// **'已复制 GitHub 发布页链接至剪贴板'**
  String get updateReleaseLinkCopied;

  /// No description provided for @updateUpToDateTitle.
  ///
  /// In zh, this message translates to:
  /// **'当前已是最新版本'**
  String get updateUpToDateTitle;

  /// No description provided for @updateUpToDateSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'暂无可用更新，您已享受最新特性与安全优化。'**
  String get updateUpToDateSubtitle;

  /// No description provided for @updateNewVersionTitle.
  ///
  /// In zh, this message translates to:
  /// **'发现新版本'**
  String get updateNewVersionTitle;

  /// No description provided for @updateCurrentVersion.
  ///
  /// In zh, this message translates to:
  /// **'当前版本: v{version}'**
  String updateCurrentVersion(String version);

  /// No description provided for @updatePackageSize.
  ///
  /// In zh, this message translates to:
  /// **'安装包: {size}'**
  String updatePackageSize(String size);

  /// No description provided for @updateDownloading.
  ///
  /// In zh, this message translates to:
  /// **'下载中'**
  String get updateDownloading;

  /// No description provided for @updateDownloadingProgress.
  ///
  /// In zh, this message translates to:
  /// **'正在下载安装包 ({received} / {total})'**
  String updateDownloadingProgress(String received, String total);

  /// No description provided for @updateDownloadingBytes.
  ///
  /// In zh, this message translates to:
  /// **'正在下载安装包 ({received})'**
  String updateDownloadingBytes(String received);

  /// No description provided for @updateWaitingPermission.
  ///
  /// In zh, this message translates to:
  /// **'安装包已下载完成。请在系统设置中开启“允许安装来自此来源的应用”，返回后点击“继续安装”。'**
  String get updateWaitingPermission;

  /// No description provided for @updateReadyToInstall.
  ///
  /// In zh, this message translates to:
  /// **'已拉起系统安装界面；若未自动弹出，可点击下方“重新安装”。'**
  String get updateReadyToInstall;

  /// No description provided for @updateNotesHeader.
  ///
  /// In zh, this message translates to:
  /// **'更新日志'**
  String get updateNotesHeader;

  /// No description provided for @updateNotesEmpty.
  ///
  /// In zh, this message translates to:
  /// **'本次更新包含了性能改进与功能优化。'**
  String get updateNotesEmpty;

  /// No description provided for @updateCancelDownload.
  ///
  /// In zh, this message translates to:
  /// **'取消下载'**
  String get updateCancelDownload;

  /// No description provided for @updatePermissionSettings.
  ///
  /// In zh, this message translates to:
  /// **'权限设置'**
  String get updatePermissionSettings;

  /// No description provided for @updateContinueInstall.
  ///
  /// In zh, this message translates to:
  /// **'继续安装'**
  String get updateContinueInstall;

  /// No description provided for @updateReinstall.
  ///
  /// In zh, this message translates to:
  /// **'重新安装'**
  String get updateReinstall;

  /// No description provided for @updateBrowser.
  ///
  /// In zh, this message translates to:
  /// **'浏览器'**
  String get updateBrowser;

  /// No description provided for @updateRetryDownload.
  ///
  /// In zh, this message translates to:
  /// **'重试下载'**
  String get updateRetryDownload;

  /// No description provided for @updateOpenReleasePage.
  ///
  /// In zh, this message translates to:
  /// **'打开发布页'**
  String get updateOpenReleasePage;

  /// No description provided for @updateCopyReleaseUrlTooltip.
  ///
  /// In zh, this message translates to:
  /// **'复制发布页链接'**
  String get updateCopyReleaseUrlTooltip;

  /// No description provided for @updateViewInBrowserTooltip.
  ///
  /// In zh, this message translates to:
  /// **'在浏览器中查看'**
  String get updateViewInBrowserTooltip;

  /// No description provided for @updateNowWithSize.
  ///
  /// In zh, this message translates to:
  /// **'立即更新 ({size})'**
  String updateNowWithSize(String size);

  /// No description provided for @updateNow.
  ///
  /// In zh, this message translates to:
  /// **'立即下载更新'**
  String get updateNow;

  /// No description provided for @updateGoToReleases.
  ///
  /// In zh, this message translates to:
  /// **'前往发布页'**
  String get updateGoToReleases;

  /// No description provided for @s3E2eeLabel.
  ///
  /// In zh, this message translates to:
  /// **'端到端加密口令（可选）'**
  String get s3E2eeLabel;

  /// No description provided for @s3E2eeHint.
  ///
  /// In zh, this message translates to:
  /// **'留空则明文同步；已配置请勿清空，以免上传未加密内容'**
  String get s3E2eeHint;

  /// No description provided for @syncOkSummary.
  ///
  /// In zh, this message translates to:
  /// **'同步完成：上传 {uploaded} 篇，下载 {downloaded} 篇，冲突 {conflicts} 处'**
  String syncOkSummary(int uploaded, int downloaded, int conflicts);

  /// No description provided for @syncOkTargetReset.
  ///
  /// In zh, this message translates to:
  /// **'检测到同步目标变更，已重置本地同步基线 · 上传 {uploaded} 篇，下载 {downloaded} 篇，冲突 {conflicts} 处'**
  String syncOkTargetReset(int uploaded, int downloaded, int conflicts);

  /// No description provided for @editorUnsavedTitle.
  ///
  /// In zh, this message translates to:
  /// **'放弃未保存的修改？'**
  String get editorUnsavedTitle;

  /// No description provided for @editorUnsavedBody.
  ///
  /// In zh, this message translates to:
  /// **'返回将会丢弃本次编辑内容。'**
  String get editorUnsavedBody;

  /// No description provided for @editorDiscard.
  ///
  /// In zh, this message translates to:
  /// **'放弃修改'**
  String get editorDiscard;

  /// No description provided for @editorKeepEditing.
  ///
  /// In zh, this message translates to:
  /// **'继续编辑'**
  String get editorKeepEditing;

  /// No description provided for @editorSaveAndExit.
  ///
  /// In zh, this message translates to:
  /// **'保存并退出'**
  String get editorSaveAndExit;

  /// No description provided for @editorDraftFoundTitle.
  ///
  /// In zh, this message translates to:
  /// **'发现未保存的草稿'**
  String get editorDraftFoundTitle;

  /// No description provided for @editorDraftFoundBody.
  ///
  /// In zh, this message translates to:
  /// **'上次离开应用时有尚未保存的编辑内容，是否恢复？'**
  String get editorDraftFoundBody;

  /// No description provided for @editorDraftRestore.
  ///
  /// In zh, this message translates to:
  /// **'恢复草稿'**
  String get editorDraftRestore;

  /// No description provided for @editorDraftDiscard.
  ///
  /// In zh, this message translates to:
  /// **'丢弃草稿'**
  String get editorDraftDiscard;

  /// No description provided for @editorExternalConflictTitle.
  ///
  /// In zh, this message translates to:
  /// **'检测到外部修改'**
  String get editorExternalConflictTitle;

  /// No description provided for @editorExternalConflictBody.
  ///
  /// In zh, this message translates to:
  /// **'此笔记在你编辑期间已被外部程序或同步修改。覆盖会丢失外部内容。'**
  String get editorExternalConflictBody;

  /// No description provided for @editorOverwrite.
  ///
  /// In zh, this message translates to:
  /// **'保留我的并覆盖'**
  String get editorOverwrite;

  /// No description provided for @editorReloadDisk.
  ///
  /// In zh, this message translates to:
  /// **'重载磁盘版本'**
  String get editorReloadDisk;

  /// No description provided for @noteReadOnlyNonUtf8.
  ///
  /// In zh, this message translates to:
  /// **'此文件不是 UTF-8 编码，已按只读模式打开以防损坏原字节。'**
  String get noteReadOnlyNonUtf8;

  /// No description provided for @readerImageMissing.
  ///
  /// In zh, this message translates to:
  /// **'找不到图片：{path}'**
  String readerImageMissing(String path);

  /// No description provided for @vaultCreateFailed.
  ///
  /// In zh, this message translates to:
  /// **'无法创建笔记（可能已存在同名笔记）'**
  String get vaultCreateFailed;

  /// No description provided for @encCardTitle.
  ///
  /// In zh, this message translates to:
  /// **'已加密内容块'**
  String get encCardTitle;

  /// No description provided for @encCardSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'Argon2id + XChaCha20 · 点击解锁查看或编辑'**
  String get encCardSubtitle;

  /// No description provided for @encCardUnlockBtn.
  ///
  /// In zh, this message translates to:
  /// **'解锁查看'**
  String get encCardUnlockBtn;

  /// No description provided for @encUnlockTitle.
  ///
  /// In zh, this message translates to:
  /// **'解锁加密内容块'**
  String get encUnlockTitle;

  /// No description provided for @encUnlockPassHint.
  ///
  /// In zh, this message translates to:
  /// **'输入加密口令'**
  String get encUnlockPassHint;

  /// No description provided for @encUnlockVerifying.
  ///
  /// In zh, this message translates to:
  /// **'正在验证…'**
  String get encUnlockVerifying;

  /// No description provided for @encUnlockFailed.
  ///
  /// In zh, this message translates to:
  /// **'解锁失败：{error}'**
  String encUnlockFailed(String error);

  /// No description provided for @encViewTitle.
  ///
  /// In zh, this message translates to:
  /// **'已解密内容（仅保存在内存中）'**
  String get encViewTitle;

  /// No description provided for @encViewSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'切换后台将自动关闭并擦除明文'**
  String get encViewSubtitle;

  /// No description provided for @encViewSaveBtn.
  ///
  /// In zh, this message translates to:
  /// **'保存并重新加密'**
  String get encViewSaveBtn;

  /// No description provided for @encViewDecryptPermBtn.
  ///
  /// In zh, this message translates to:
  /// **'永久解密为明文'**
  String get encViewDecryptPermBtn;

  /// No description provided for @encViewCopyBtn.
  ///
  /// In zh, this message translates to:
  /// **'复制明文'**
  String get encViewCopyBtn;

  /// No description provided for @encViewCopied.
  ///
  /// In zh, this message translates to:
  /// **'已复制解密内容'**
  String get encViewCopied;

  /// No description provided for @encViewSaved.
  ///
  /// In zh, this message translates to:
  /// **'已保存并重新加密'**
  String get encViewSaved;

  /// No description provided for @encViewDecrypted.
  ///
  /// In zh, this message translates to:
  /// **'已永久解密为明文'**
  String get encViewDecrypted;

  /// No description provided for @encCreateTitle.
  ///
  /// In zh, this message translates to:
  /// **'加密内容块'**
  String get encCreateTitle;

  /// No description provided for @encCreateTextLabel.
  ///
  /// In zh, this message translates to:
  /// **'要加密的内容'**
  String get encCreateTextLabel;

  /// No description provided for @encCreateTextHint.
  ///
  /// In zh, this message translates to:
  /// **'输入需要加密保护的文字…'**
  String get encCreateTextHint;

  /// No description provided for @encCreatePassHint.
  ///
  /// In zh, this message translates to:
  /// **'输入加密口令'**
  String get encCreatePassHint;

  /// No description provided for @encCreateConfirmHint.
  ///
  /// In zh, this message translates to:
  /// **'再次输入确认口令'**
  String get encCreateConfirmHint;

  /// No description provided for @encCreatePassEmpty.
  ///
  /// In zh, this message translates to:
  /// **'口令不能为空'**
  String get encCreatePassEmpty;

  /// No description provided for @encCreatePassMismatch.
  ///
  /// In zh, this message translates to:
  /// **'两次输入的口令不一致'**
  String get encCreatePassMismatch;

  /// No description provided for @encCreateTextEmpty.
  ///
  /// In zh, this message translates to:
  /// **'请输入要加密的内容'**
  String get encCreateTextEmpty;

  /// No description provided for @encCreateIrrecoverableWarn.
  ///
  /// In zh, this message translates to:
  /// **'请务必牢记此口令：本地不会保存你的口令，一旦忘记，加密内容将永久无法找回。'**
  String get encCreateIrrecoverableWarn;

  /// No description provided for @encCreateBtn.
  ///
  /// In zh, this message translates to:
  /// **'加密并插入'**
  String get encCreateBtn;

  /// No description provided for @encCreateSuccess.
  ///
  /// In zh, this message translates to:
  /// **'已加密内容块'**
  String get encCreateSuccess;

  /// No description provided for @encEditorToolLabel.
  ///
  /// In zh, this message translates to:
  /// **'加密'**
  String get encEditorToolLabel;

  /// No description provided for @encEditorMenuLabel.
  ///
  /// In zh, this message translates to:
  /// **'加密选中内容'**
  String get encEditorMenuLabel;

  /// No description provided for @lanUnlockTitle.
  ///
  /// In zh, this message translates to:
  /// **'确认解锁桌面端霁月？'**
  String get lanUnlockTitle;

  /// No description provided for @lanUnlockSubtitle.
  ///
  /// In zh, this message translates to:
  /// **'局域网一次性令牌，确认后将立即解锁电脑端并作废。'**
  String get lanUnlockSubtitle;

  /// No description provided for @lanUnlockHost.
  ///
  /// In zh, this message translates to:
  /// **'目标地址：{host}'**
  String lanUnlockHost(String host);

  /// No description provided for @lanUnlockConfirmBtn.
  ///
  /// In zh, this message translates to:
  /// **'确认解锁'**
  String get lanUnlockConfirmBtn;

  /// No description provided for @lanUnlockSuccess.
  ///
  /// In zh, this message translates to:
  /// **'已发送解锁确认，电脑端正在解锁'**
  String get lanUnlockSuccess;

  /// No description provided for @lanUnlockFailed.
  ///
  /// In zh, this message translates to:
  /// **'解锁请求失败：{error}'**
  String lanUnlockFailed(String error);

  /// No description provided for @graphTitle.
  ///
  /// In zh, this message translates to:
  /// **'知识图谱'**
  String get graphTitle;

  /// No description provided for @graphLocalTitle.
  ///
  /// In zh, this message translates to:
  /// **'局部图谱'**
  String get graphLocalTitle;

  /// No description provided for @graphModeGlobal.
  ///
  /// In zh, this message translates to:
  /// **'全局'**
  String get graphModeGlobal;

  /// No description provided for @graphModeLocal.
  ///
  /// In zh, this message translates to:
  /// **'局部'**
  String get graphModeLocal;

  /// No description provided for @graphDepth1.
  ///
  /// In zh, this message translates to:
  /// **'1 跳'**
  String get graphDepth1;

  /// No description provided for @graphDepth2.
  ///
  /// In zh, this message translates to:
  /// **'2 跳'**
  String get graphDepth2;

  /// No description provided for @graphFilterTooltip.
  ///
  /// In zh, this message translates to:
  /// **'筛选与选项'**
  String get graphFilterTooltip;

  /// No description provided for @graphSearchHint.
  ///
  /// In zh, this message translates to:
  /// **'筛选节点标题或标签…'**
  String get graphSearchHint;

  /// No description provided for @graphTagAll.
  ///
  /// In zh, this message translates to:
  /// **'全部标签'**
  String get graphTagAll;

  /// No description provided for @graphShowIsolated.
  ///
  /// In zh, this message translates to:
  /// **'显示孤立笔记'**
  String get graphShowIsolated;

  /// No description provided for @graphShowIsolatedSub.
  ///
  /// In zh, this message translates to:
  /// **'展示暂无双链连接的笔记'**
  String get graphShowIsolatedSub;

  /// No description provided for @graphStats.
  ///
  /// In zh, this message translates to:
  /// **'{nodes} 节点 · {edges} 连线'**
  String graphStats(int nodes, int edges);

  /// No description provided for @graphEmptyTitle.
  ///
  /// In zh, this message translates to:
  /// **'暂无可展示的图谱节点'**
  String get graphEmptyTitle;

  /// No description provided for @graphEmptySubtitle.
  ///
  /// In zh, this message translates to:
  /// **'在笔记中使用 [[双链]] 连接思路，或调整上方筛选条件'**
  String get graphEmptySubtitle;

  /// No description provided for @graphZoomInTooltip.
  ///
  /// In zh, this message translates to:
  /// **'放大'**
  String get graphZoomInTooltip;

  /// No description provided for @graphZoomOutTooltip.
  ///
  /// In zh, this message translates to:
  /// **'缩小'**
  String get graphZoomOutTooltip;

  /// No description provided for @graphFitTooltip.
  ///
  /// In zh, this message translates to:
  /// **'适应屏幕'**
  String get graphFitTooltip;

  /// No description provided for @graphNodeLinksCount.
  ///
  /// In zh, this message translates to:
  /// **'{count} 条连接'**
  String graphNodeLinksCount(int count);

  /// No description provided for @graphOpenNote.
  ///
  /// In zh, this message translates to:
  /// **'打开笔记'**
  String get graphOpenNote;

  /// No description provided for @graphFocusLocal.
  ///
  /// In zh, this message translates to:
  /// **'看局部图谱'**
  String get graphFocusLocal;

  /// No description provided for @graphResetGlobal.
  ///
  /// In zh, this message translates to:
  /// **'查看全局图谱'**
  String get graphResetGlobal;

  /// No description provided for @vaultGraphTooltip.
  ///
  /// In zh, this message translates to:
  /// **'知识图谱'**
  String get vaultGraphTooltip;

  /// No description provided for @drawerGraph.
  ///
  /// In zh, this message translates to:
  /// **'知识图谱'**
  String get drawerGraph;

  /// No description provided for @readerOpenLocalGraph.
  ///
  /// In zh, this message translates to:
  /// **'查看局部图谱'**
  String get readerOpenLocalGraph;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en', 'zh'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
    case 'zh':
      return AppLocalizationsZh();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
