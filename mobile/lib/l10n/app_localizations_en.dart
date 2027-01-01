// ignore: unused_import
import 'package:intl/intl.dart' as intl;
import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get appTitle => 'Jiyue';

  @override
  String get appMobileTitle => 'Jiyue Mobile';

  @override
  String get commonCancel => 'Cancel';

  @override
  String get commonConfirm => 'OK';

  @override
  String get commonClose => 'Close';

  @override
  String get commonBack => 'Back';

  @override
  String get commonSave => 'Save';

  @override
  String get commonCreate => 'Create';

  @override
  String get commonDelete => 'Delete';

  @override
  String get commonRename => 'Rename';

  @override
  String get commonCopy => 'Copy';

  @override
  String get commonRetry => 'Retry';

  @override
  String get commonManage => 'Manage';

  @override
  String get commonConfigure => 'Configure';

  @override
  String get commonLater => 'Later';

  @override
  String get commonAll => 'All';

  @override
  String get commonBookmarked => 'Bookmarked';

  @override
  String get commonBookmark => 'Bookmark';

  @override
  String get commonUnknown => 'Unknown';

  @override
  String get commonRootDir => 'Root';

  @override
  String get commonSaveConfig => 'Save';

  @override
  String get commonTestConnection => 'Test Connection';

  @override
  String get commonConnecting => 'Connecting...';

  @override
  String get commonTesting => 'Testing...';

  @override
  String get commonClipboardEmpty => 'Clipboard does not contain text';

  @override
  String get tabVault => 'Vault';

  @override
  String get tabInbox => 'Inbox';

  @override
  String get tabSearch => 'Search';

  @override
  String get tabSettings => 'Settings';

  @override
  String get syncBadgeLocal => 'Local';

  @override
  String get syncBadgeExternal => 'Local Folder';

  @override
  String get syncButton => 'Sync';

  @override
  String get syncButtonBusy => 'Syncing...';

  @override
  String get syncButtonSetup => 'Set up sync';

  @override
  String get themeInkName => 'Ink';

  @override
  String get themeInkDesc => 'Deep midnight dark with ice blue · OLED focused';

  @override
  String get themeFogName => 'Fog';

  @override
  String get themeFogDesc =>
      'Cool airy light with electric blue · Crisp daytime';

  @override
  String get themePaperName => 'Paper';

  @override
  String get themePaperDesc =>
      'Warm xuan paper with pine teal · Long-form reading';

  @override
  String get themeMossName => 'Moss';

  @override
  String get themeMossDesc =>
      'Deep forest moss with soft green · Calm & easy on eyes';

  @override
  String get themeGraphiteName => 'Graphite';

  @override
  String get themeGraphiteDesc =>
      'Industrial graphite with warm coral · Minimal & steady';

  @override
  String get languageSectionTitle => 'Language';

  @override
  String get languageSystem => 'Follow System';

  @override
  String get languageSystemDesc => 'Match device language (中文 / English)';

  @override
  String get languageZh => '简体中文';

  @override
  String get languageEn => 'English';

  @override
  String get languageActive => 'Active';

  @override
  String dailyHeroTitle(String date, String weekday) {
    return 'Daily Note · $date $weekday';
  }

  @override
  String get dailyHeroSubtitle =>
      'Tap the button on the right to capture a quick note';

  @override
  String get dailyHeroAction => 'Capture';

  @override
  String get weekdayMon => 'Mon';

  @override
  String get weekdayTue => 'Tue';

  @override
  String get weekdayWed => 'Wed';

  @override
  String get weekdayThu => 'Thu';

  @override
  String get weekdayFri => 'Fri';

  @override
  String get weekdaySat => 'Sat';

  @override
  String get weekdaySun => 'Sun';

  @override
  String get onboardingSettingsTooltip => 'Appearance & Settings';

  @override
  String get onboardingTitle => 'Open or create a vault';

  @override
  String get onboardingSubtitle =>
      'Obsidian-compatible folders and plain Markdown files, fully under your control.';

  @override
  String get onboardingQrTitle => 'Scan PC vault QR code';

  @override
  String get onboardingQrBadge => 'Recommended';

  @override
  String get onboardingQrDesc =>
      'Scan the QR code in desktop Settings -> Mobile Sync to configure S3 / WebDAV and pull your vault automatically.';

  @override
  String get onboardingQrNow => 'Scan Now';

  @override
  String get onboardingPasteJson => 'Paste JSON';

  @override
  String get onboardingOpenFolderTitle => 'Open existing folder';

  @override
  String get onboardingOpenFolderBadge => 'Obsidian-ready';

  @override
  String get onboardingOpenFolderDesc =>
      'Mount an existing Markdown folder in device storage (e.g. synced via Syncthing or FolderSync).';

  @override
  String get onboardingCreateLocalTitle => 'Create blank local vault';

  @override
  String get onboardingCreateLocalBadge => 'Offline only';

  @override
  String get onboardingCreateLocalDesc =>
      'Create an empty local vault with no sample notes. You can bind cloud sync anytime in Settings.';

  @override
  String get vaultDrawerTooltip => 'Folders';

  @override
  String get vaultSearchHint => 'Search titles, paths, content or #tags...';

  @override
  String get vaultClearSearchTooltip => 'Clear search';

  @override
  String vaultSectionNotes(int count) {
    return 'Notes ($count)';
  }

  @override
  String get vaultViewFolder => 'Folders';

  @override
  String get vaultViewFlat => 'Flat';

  @override
  String get vaultEmptyTitle => 'This vault is empty';

  @override
  String get vaultNoMatchTitle => 'No matching notes';

  @override
  String get vaultEmptySyncSubtitle =>
      'Tap Sync above to pull notes from PC, or tap New Note below';

  @override
  String get vaultEmptyLocalSubtitle => 'Tap New Note below to start writing';

  @override
  String get vaultNoMatchSubtitle =>
      'Try a different keyword or switch filters';

  @override
  String get vaultNewNote => 'New Note';

  @override
  String get vaultNewNoteTitleLabel => 'Note title';

  @override
  String get vaultNewNoteTitleHint => 'Enter note title...';

  @override
  String get vaultFolderEmptyTitle => 'This folder is empty';

  @override
  String get vaultFolderEmptySubtitle => 'No notes here yet or they were moved';

  @override
  String get vaultBackToRoot => 'Back to root';

  @override
  String vaultFolderCount(int count) {
    return '$count notes';
  }

  @override
  String vaultFolderTitleBoth(String name, int dirs, int notes) {
    return '$name ($dirs folders · $notes notes)';
  }

  @override
  String vaultFolderTitleDirs(String name, int dirs) {
    return '$name ($dirs folders)';
  }

  @override
  String vaultFolderTitleNotes(String name, int notes) {
    return '$name ($notes notes)';
  }

  @override
  String get vaultDailyModalTitle => 'Quick capture to today';

  @override
  String get vaultDailyModalSubtitle =>
      'Appended to today\'s note with a timestamp';

  @override
  String get vaultDailyModalHint => 'Jot down an idea, task, or memo...';

  @override
  String get vaultDailyModalSubmit => 'Append to daily note';

  @override
  String drawerNoteCount(int count) {
    return '$count notes';
  }

  @override
  String get drawerCloseTooltip => 'Close sidebar';

  @override
  String get drawerAllNotes => 'All notes';

  @override
  String get drawerDirectory => 'Folders';

  @override
  String get drawerEmpty => 'No notes yet';

  @override
  String get drawerSwitchVault => 'Switch';

  @override
  String get readerNotFoundTitle => 'Note not found';

  @override
  String readerNotFoundSubtitle(String path) {
    return 'This note may have been moved or deleted ($path)';
  }

  @override
  String get readerModeRead => 'Read';

  @override
  String get readerModeEdit => 'Edit';

  @override
  String get readerAiTooltip => 'AI Polish / Summary';

  @override
  String get readerThemeTooltip => 'Toggle Ink / Fog theme';

  @override
  String get readerMoreTooltip => 'Details & actions';

  @override
  String readerMetaLine(int chars, int outlinks, int backlinks) {
    return '$chars chars · $outlinks outlinks · $backlinks backlinks';
  }

  @override
  String get readerActionOutline => 'Outline';

  @override
  String get readerActionLinks => 'Links';

  @override
  String readerActionLinksCount(int count) {
    return 'Links ($count)';
  }

  @override
  String get readerBookmarkAdded => 'Added to bookmarks';

  @override
  String get readerBookmarkRemoved => 'Removed from bookmarks';

  @override
  String get readerOpenUrlFailed => 'Unable to open external link';

  @override
  String get readerCreateLinkTitle => 'Linked note does not exist';

  @override
  String readerCreateLinkContent(String title) {
    return 'Note \"$title\" does not exist yet. Create and edit it now?';
  }

  @override
  String get readerCreateLinkAction => 'Create note';

  @override
  String get readerOutlineTitle => 'Outline';

  @override
  String readerOutlineSubtitle(int count) {
    return '$count headings, tap to jump';
  }

  @override
  String get readerOutlineEmptyTitle => 'No headings in this note';

  @override
  String get readerOutlineEmptySubtitle =>
      'Add Markdown # headings to build an outline';

  @override
  String get readerLinksTitle => 'Links';

  @override
  String readerLinksSubtitle(int backlinks, int outlinks) {
    return '$backlinks backlinks · $outlinks outlinks';
  }

  @override
  String get readerBacklinksHeader => 'Backlinks (referencing this note)';

  @override
  String get readerBacklinksEmpty => 'No notes reference this document yet';

  @override
  String get readerOutlinksHeader => 'Outlinks (linked from this note)';

  @override
  String get readerOutlinksEmpty => 'No [[wikilinks]] in this note';

  @override
  String get readerMoreTitle => 'Note details & actions';

  @override
  String get readerStatsHeader => 'Stats & metadata';

  @override
  String get readerStatCharsLabel => 'Total / non-space chars';

  @override
  String readerStatCharsValue(int total, int nonSpace) {
    return '$total / $nonSpace';
  }

  @override
  String get readerStatLinesLabel => 'Lines / read time';

  @override
  String readerStatLinesValue(int lines, int minutes) {
    return '$lines lines · ~$minutes min';
  }

  @override
  String get readerStatLinksLabel => 'Links';

  @override
  String readerStatLinksValue(int outlinks, int backlinks) {
    return '$outlinks outlinks · $backlinks backlinks';
  }

  @override
  String get readerStatModifiedLabel => 'Modified';

  @override
  String get readerStatPathLabel => 'Path';

  @override
  String get readerDocActionsHeader => 'Actions';

  @override
  String get readerCopyAll => 'Copy all';

  @override
  String get readerCopyAllDone => 'Copied Markdown content to clipboard';

  @override
  String get readerExportShare => 'Share';

  @override
  String get readerShareFallback =>
      'System share unavailable; copied file path instead';

  @override
  String get readerDeleteNote => 'Delete';

  @override
  String get readerRenameTitle => 'Rename note';

  @override
  String get readerRenameLabel => 'New title';

  @override
  String get readerRenameHint => 'Enter new title...';

  @override
  String readerRenameDone(String title) {
    return 'Renamed to \"$title\"';
  }

  @override
  String get readerRenameFailed =>
      'Rename failed: duplicate name or invalid characters';

  @override
  String readerDeleteConfirm(String title) {
    return 'Permanently delete \"$title\"? This cannot be undone.';
  }

  @override
  String get readerDeleteAction => 'Delete';

  @override
  String get readerDeleteFailed => 'Delete failed. Check write permissions.';

  @override
  String get readerAiEmpty => 'Note is empty';

  @override
  String get readerAiReplaced => 'Updated note content';

  @override
  String get readerAiInserted => 'Inserted at the end of note';

  @override
  String get readerAiSaveFailed => 'Failed to save update';

  @override
  String get editorSaveFailed => 'Save failed. Check write permissions.';

  @override
  String get editorAiEmpty => 'Note is empty';

  @override
  String get editorSaving => 'Saving';

  @override
  String get editorDone => 'Done';

  @override
  String get editorAiPolish => 'AI Polish';

  @override
  String get editorToolWikilink => 'Wikilink';

  @override
  String get editorToolH1 => 'Heading 1';

  @override
  String get editorToolH2 => 'Heading 2';

  @override
  String get editorToolTodo => 'Task';

  @override
  String get editorToolBold => 'Bold';

  @override
  String get editorToolCode => 'Code';

  @override
  String get editorToolQuote => '> Quote';

  @override
  String get editorToolQuoteTooltip => 'Blockquote';

  @override
  String get editorBodyHint =>
      'Start writing Markdown (supports [[wikilinks]])...';

  @override
  String get inboxSavedStream => 'Saved to inbox';

  @override
  String get inboxSavedTodo => 'Added task';

  @override
  String get inboxSavedDaily => 'Appended to today\'s note';

  @override
  String get inboxImageImported => 'Image imported to inbox';

  @override
  String get inboxEntryRemoved => 'Entry removed';

  @override
  String get inboxQuickCapture => 'Quick capture';

  @override
  String get inboxTodayDaily => 'Today';

  @override
  String get inboxHintStream => 'Capture a thought, quote, or memo...';

  @override
  String get inboxHintTodo => 'Add a task (written as - [ ] )...';

  @override
  String get inboxHintDaily => 'Append to today\'s timeline...';

  @override
  String get inboxModeStream => 'Inbox';

  @override
  String get inboxModeTodo => 'Task';

  @override
  String get inboxModeDaily => 'Daily';

  @override
  String get inboxImportImageTooltip => 'Import image to inbox';

  @override
  String get inboxRecord => 'Save';

  @override
  String inboxTabStreamCount(int count) {
    return 'Inbox ($count)';
  }

  @override
  String inboxTabTodosCount(int count) {
    return 'Tasks ($count)';
  }

  @override
  String get inboxHideDone => 'Hide done';

  @override
  String get inboxShowDone => 'Show done';

  @override
  String get inboxEmptyTitle => 'No captures yet';

  @override
  String inboxEmptySubtitle(String path) {
    return 'Type above to write to $path, or share text/images from other apps';
  }

  @override
  String get inboxCopyTooltip => 'Copy';

  @override
  String get inboxCopied => 'Copied capture content';

  @override
  String get inboxRemoveTooltip => 'Remove';

  @override
  String get inboxTodosEmptyTitle => 'No pending tasks';

  @override
  String get inboxTodosEmptySubtitle =>
      'Use - [ ] in inbox, daily notes, or any note to collect tasks here';

  @override
  String get inboxGroupToday => 'Today';

  @override
  String get inboxGroupCore => 'Inbox';

  @override
  String get inboxGroupNote => 'Note';

  @override
  String get settingsTitle => 'Appearance & Settings';

  @override
  String get settingsSubtitle =>
      'Shares SSOT themes and multi-vault config with desktop';

  @override
  String get settingsThemeSection => 'Theme';

  @override
  String get settingsThemeActive => 'Active';

  @override
  String settingsVaultsSection(int count) {
    return 'Vaults ($count)';
  }

  @override
  String settingsVaultBadge(String badge, int count) {
    return '$badge · $count notes';
  }

  @override
  String get settingsVaultNotOpen => 'Not open';

  @override
  String get settingsSwitchManage => 'Switch / Manage';

  @override
  String get settingsCopyPath => 'Copy path';

  @override
  String get settingsPathCopied => 'Vault path copied to clipboard';

  @override
  String get settingsImportSection => 'Cross-device import';

  @override
  String get settingsImportBadge => 'Zero typing';

  @override
  String get settingsImportDesc =>
      'Scan the QR code from desktop Settings -> Mobile Sync to set up a synced vault with S3 / WebDAV, Memos, and AI configs.';

  @override
  String get settingsScanImport => 'Scan QR';

  @override
  String get settingsPasteCode => 'Paste code';

  @override
  String get settingsImportSummaryNone => 'Config imported';

  @override
  String settingsImportSummary(String items) {
    return 'Configured: $items';
  }

  @override
  String settingsSummaryAi(int count) {
    return 'AI ($count providers)';
  }

  @override
  String get settingsSummaryMemos => 'Memos (linked)';

  @override
  String get settingsAiSection => 'AI Assistant';

  @override
  String settingsAiDefault(String name) {
    return 'Default: $name';
  }

  @override
  String get settingsAiUnconfigured => 'No AI provider configured';

  @override
  String settingsAiModel(String model) {
    return 'Model: $model';
  }

  @override
  String get settingsAiAddHint => 'Tap to add an OpenAI or Anthropic provider';

  @override
  String get settingsSyncSection => 'Cloud Sync';

  @override
  String settingsSyncS3Bucket(String bucket) {
    return 'S3 bucket: $bucket';
  }

  @override
  String get settingsSyncLocal => 'Local-only vault';

  @override
  String settingsSyncPrefix(String prefix) {
    return 'Prefix: $prefix';
  }

  @override
  String get settingsSyncBucketRoot => '(bucket root)';

  @override
  String settingsSyncDavRoot(String root) {
    return 'Remote path: $root';
  }

  @override
  String get settingsSyncAddHint =>
      'Bind S3 or WebDAV anytime for multi-device sync';

  @override
  String get settingsMemosSection => 'Memos';

  @override
  String settingsMemosEndpoint(String endpoint) {
    return 'Endpoint: $endpoint';
  }

  @override
  String get settingsMemosUnconfigured => 'Memos not configured';

  @override
  String get settingsMemosSavedHint =>
      'Token saved (config & connection test only on mobile; sync/post on desktop).';

  @override
  String get settingsMemosAddHint =>
      'Config & connection test only on mobile; sync/post on desktop.';

  @override
  String get settingsAboutSection => 'About';

  @override
  String get settingsUpdateSection => 'Version & Updates';

  @override
  String settingsVersionFoss(String version) {
    return 'Version: v$version (FOSS)';
  }

  @override
  String settingsVersion(String version) {
    return 'Version: v$version';
  }

  @override
  String get settingsOpenReleases => 'Releases';

  @override
  String get settingsCheckingUpdate => 'Checking...';

  @override
  String get settingsCheckUpdate => 'Check Updates';

  @override
  String get settingsReleaseLinkCopied =>
      'Release page URL copied to clipboard';

  @override
  String settingsAlreadyLatest(String version) {
    return 'You\'re up to date (v$version)';
  }

  @override
  String settingsCheckUpdateFailed(String error) {
    return 'Update check failed: $error';
  }

  @override
  String get settingsOpenInBrowser => 'Open in browser';

  @override
  String get vaultSwitcherTitle => 'Vaults';

  @override
  String get vaultSwitcherSubtitle =>
      'Local folders, external Obsidian vaults, and isolated S3 prefixes';

  @override
  String get vaultSwitcherEmptyTitle => 'No vaults added yet';

  @override
  String get vaultSwitcherEmptySubtitle =>
      'Create, open, or scan a QR code below';

  @override
  String get vaultSwitcherAddHeader => 'Add vault';

  @override
  String get vaultSwitcherOpenFolder => 'Open folder';

  @override
  String get vaultSwitcherNewLocal => 'New local';

  @override
  String get vaultSwitcherRemoveTooltip => 'Remove from list';

  @override
  String get vaultSwitcherRemoveTitle => 'Remove vault';

  @override
  String vaultSwitcherRemoveContent(String name) {
    return 'Remove \"$name\" from the list? Local folders and Markdown files on disk will NOT be deleted.';
  }

  @override
  String get vaultSwitcherRemoveAction => 'Remove';

  @override
  String get vaultActionDefaultName => 'My Notes';

  @override
  String get vaultActionCreateTitle => 'Create local vault';

  @override
  String get vaultActionCreateLabel => 'Vault name';

  @override
  String get vaultActionCreateHint => 'e.g. Knowledge Base, Work Notes...';

  @override
  String get vaultActionCreateDesc =>
      'Creates an empty local folder with no sample notes. Bind S3 / WebDAV anytime in Settings.';

  @override
  String vaultActionCreated(String name) {
    return 'Created local vault \"$name\"';
  }

  @override
  String get vaultActionPermTitle => 'Storage permission required';

  @override
  String get vaultActionPermContent =>
      'Opening a local Obsidian folder requires \"All files access\" to read and write Markdown notes and attachments.';

  @override
  String get vaultActionPermGrant => 'Grant';

  @override
  String get vaultActionPermDenied =>
      'Storage permission denied; cannot open external folder';

  @override
  String vaultActionOpened(String name, int count) {
    return 'Opened \"$name\" ($count notes indexed)';
  }

  @override
  String get vaultActionManualPathTitle => 'Enter vault folder path';

  @override
  String get vaultActionManualPathLabel => 'Absolute folder path';

  @override
  String get vaultActionManualPathHint =>
      'e.g. /storage/emulated/0/Documents/Obsidian';

  @override
  String get vaultActionManualPathOpen => 'Open';

  @override
  String get vaultActionInvalidConfig =>
      'Not a valid Jiyue configuration payload';

  @override
  String vaultActionParseFailed(String error) {
    return 'Failed to parse config payload: $error';
  }

  @override
  String get vaultActionImportTitle => 'Import desktop config';

  @override
  String get vaultActionImportSubtitleSync =>
      'Includes cloud sync; create and pull your vault in one tap';

  @override
  String get vaultActionImportSubtitlePlain =>
      'Includes service configurations';

  @override
  String get vaultActionImportModeNew => 'Create synced vault';

  @override
  String get vaultActionImportModeCurrent => 'Apply to current';

  @override
  String get vaultActionImportNameLabel => 'New vault name';

  @override
  String get vaultActionImportNameHint => 'Defaults to desktop vault name';

  @override
  String get vaultActionImportS3Header => 'S3 storage';

  @override
  String vaultActionImportBucket(String bucket) {
    return 'Bucket: $bucket';
  }

  @override
  String vaultActionImportEndpoint(String endpoint) {
    return 'Endpoint: $endpoint';
  }

  @override
  String vaultActionImportPrefix(String prefix) {
    return 'Prefix: $prefix';
  }

  @override
  String get vaultActionImportDavHeader => 'WebDAV sync';

  @override
  String vaultActionImportDavRoot(String root) {
    return 'Remote path: $root';
  }

  @override
  String get vaultActionImportPullTitle => 'Sync from cloud right after import';

  @override
  String get vaultActionImportPullSubtitle =>
      'Automatically pull folders and Markdown files from desktop';

  @override
  String vaultActionImportAiHeader(int count) {
    return 'AI assistant ($count providers)';
  }

  @override
  String get vaultActionImportMemosHeader => 'Memos';

  @override
  String vaultActionImportMemosEndpoint(String endpoint) {
    return 'Endpoint: $endpoint';
  }

  @override
  String get vaultActionImportMemosToken => 'Access token: included';

  @override
  String get vaultActionImporting => 'Applying...';

  @override
  String get vaultActionImportConfirm => 'Import';

  @override
  String get vaultActionImportDone => 'Desktop configuration imported';

  @override
  String vaultActionImportSyncFailed(String message) {
    return 'Vault configured, but initial pull failed: $message';
  }

  @override
  String shareSavedFiles(int count) {
    return 'Saved $count shared files to inbox and attachments';
  }

  @override
  String get shareImportFilesFailed => 'Failed to import shared files';

  @override
  String get shareTargetTodo => 'Tasks';

  @override
  String shareSavedTo(String target) {
    return 'Saved shared content to $target';
  }

  @override
  String get shareTitleFiles => 'Import shared files to inbox';

  @override
  String get shareTitleText => 'Save shared content to Jiyue';

  @override
  String shareSubtitleFiles(int count) {
    return '$count files will be saved to attachments and logged in inbox';
  }

  @override
  String get shareSubtitleText =>
      'Edit before saving to inbox, tasks, or today\'s note';

  @override
  String get shareLabelFilesNote => 'Note (optional)';

  @override
  String get shareLabelText => 'Content';

  @override
  String get shareHintFilesNote => 'Add a note for the imported attachment...';

  @override
  String get shareHintText => 'Shared text...';

  @override
  String get shareSubmitFiles => 'Import & Save';

  @override
  String get shareSubmitText => 'Save to Vault';

  @override
  String get s3Title => 'Vault Sync';

  @override
  String s3Subtitle(String name) {
    return 'Vault: $name (isolated by prefix)';
  }

  @override
  String get s3TabS3 => 'S3 Storage';

  @override
  String get s3EndpointLabel => 'S3 Endpoint URL';

  @override
  String get s3EndpointHint => 'e.g. https://s3.init.cool or R2 endpoint';

  @override
  String get s3BucketLabel => 'Bucket';

  @override
  String get s3BucketHint => 'e.g. jiyue';

  @override
  String get s3RegionLabel => 'Region';

  @override
  String get s3AccessKeyLabel => 'Access Key ID';

  @override
  String get s3AccessKeyHint => 'Enter S3 access key ID';

  @override
  String get s3SecretKeyLabel => 'Secret Access Key';

  @override
  String get s3SecretKeyHint => 'Enter S3 secret access key';

  @override
  String get s3PrefixLabel => 'Root Prefix (multi-vault isolation)';

  @override
  String get s3PrefixHint => 'e.g. jiyue/MyObsidian/ (must match desktop)';

  @override
  String get s3PathStyleTitle => 'Path-style addressing';

  @override
  String get s3PathStyleSubtitle => 'For MinIO, RustFS, and self-hosted S3';

  @override
  String get s3DavEndpointLabel => 'WebDAV Endpoint URL';

  @override
  String get s3DavEndpointHint => 'e.g. https://dav.example.com/dav/';

  @override
  String get s3DavUserLabel => 'Username';

  @override
  String get s3DavUserHint => 'Enter WebDAV username';

  @override
  String get s3DavPassLabel => 'Password / App token';

  @override
  String get s3DavPassHint => 'Enter WebDAV password';

  @override
  String get s3DavRootLabel => 'Remote Root Path';

  @override
  String get s3DavRootHint => 'e.g. jiyue/MyObsidian/';

  @override
  String get s3NeedFields => 'Enter both S3 Endpoint URL and Bucket';

  @override
  String get s3NeedDavEndpoint => 'Enter WebDAV Endpoint URL';

  @override
  String get s3TestingMsg =>
      'Checking reachability, listing, and write access via Rust engine...';

  @override
  String get s3TestOk => 'Connection verified (read/write OK)';

  @override
  String get s3TestFailed => 'Connection check failed';

  @override
  String get s3SaveMissing => 'S3 endpoint and bucket are required';

  @override
  String get s3SaveDone => 'S3 sync config saved for this vault';

  @override
  String get s3DavSaveMissing => 'WebDAV endpoint is required';

  @override
  String get s3DavSaveDone => 'WebDAV sync config saved for this vault';

  @override
  String get s3UnbindDone => 'Sync unlinked; vault is now local-only';

  @override
  String get s3TestingBtn => 'Checking...';

  @override
  String get s3TestBtn => 'Test Connection';

  @override
  String get s3UnbindBtn => 'Unlink cloud sync (keep local notes)';

  @override
  String get memosTitle => 'Memos Configuration';

  @override
  String get memosSubtitle => 'Connect a self-hosted or cloud Memos instance';

  @override
  String get memosEndpointLabel => 'Memos Endpoint URL';

  @override
  String get memosEndpointHint => 'e.g. https://memo.init.cool';

  @override
  String get memosTokenLabel => 'Access Token';

  @override
  String get memosTokenHint => 'e.g. memos_pat_xxx';

  @override
  String get memosNeedEndpoint => 'Enter Memos endpoint URL first';

  @override
  String get memosConnecting => 'Connecting to Memos...';

  @override
  String memosTestOk(int ms, int status) {
    return 'Memos responded OK (${ms}ms, HTTP $status)';
  }

  @override
  String memosTestFailed(String error) {
    return 'Failed to connect to Memos: $error';
  }

  @override
  String get memosSaveMissing => 'Endpoint URL is required';

  @override
  String get memosSaveDone => 'Memos configuration saved';

  @override
  String get aiTitle => 'AI Assistant & Providers';

  @override
  String get aiSubtitle => 'Configure OpenAI-compatible or Anthropic providers';

  @override
  String get aiEnableTitle => 'Enable AI polish & summary';

  @override
  String get aiEnableSubtitle =>
      'Offer multi-style rewriting and summaries in reader & editor';

  @override
  String aiConfiguredHeader(int count) {
    return 'Providers ($count)';
  }

  @override
  String get aiAddProvider => 'Add provider';

  @override
  String get aiEmptyTitle => 'No AI providers configured';

  @override
  String get aiEmptySubtitle =>
      'Tap Add provider above or scan the desktop QR code';

  @override
  String get aiCurrentDefault => 'Default';

  @override
  String get aiEditTooltip => 'Edit provider';

  @override
  String get aiDeleteTooltip => 'Delete provider';

  @override
  String get aiKeySet => 'API key: configured';

  @override
  String get aiKeyUnset => 'API key: missing';

  @override
  String get aiSetDefault => 'Set default';

  @override
  String get aiDefaultModel => 'Default model';

  @override
  String get aiSaveApply => 'Save & apply AI settings';

  @override
  String get aiSaved => 'AI configuration saved';

  @override
  String aiProbing(String name) {
    return 'Probing $name...';
  }

  @override
  String aiProbeOk(int ms, String model) {
    return 'Connected (${ms}ms) · Model $model OK';
  }

  @override
  String aiProbeFailed(String error) {
    return 'Connection test failed: $error';
  }

  @override
  String get aiDialogAddTitle => 'Add AI Provider';

  @override
  String aiDialogEditTitle(String name) {
    return 'Edit \"$name\"';
  }

  @override
  String get aiFieldNameLabel => 'Provider name';

  @override
  String get aiFieldNameHint => 'e.g. OpenAI / DeepSeek / Ollama';

  @override
  String get aiFieldProtocolLabel => 'Protocol';

  @override
  String get aiProtocolOpenAi => 'OpenAI compatible';

  @override
  String get aiProtocolAnthropic => 'Anthropic (Claude)';

  @override
  String get aiFieldBaseUrlLabel => 'Base URL';

  @override
  String get aiFieldBaseUrlHint => 'e.g. https://api.ai.init.cool';

  @override
  String get aiFieldModelHint => 'e.g. deepseek-flash-eco / deepseek-chat';

  @override
  String get aiFieldApiKeyLabel => 'API Key';

  @override
  String get aiFieldApiKeyHint => 'Enter API key for this provider';

  @override
  String get aiTestModelHeader => 'Test model & connectivity';

  @override
  String get aiTestModelHint =>
      'Optional model override (defaults to chat model above)';

  @override
  String get aiProbingBtn => 'Probing...';

  @override
  String get aiNeedBaseUrl => 'Enter Base URL first';

  @override
  String get aiDialogTesting => 'Testing connection...';

  @override
  String aiDialogTestOk(int ms, String model) {
    return 'Connected (${ms}ms) · Model $model';
  }

  @override
  String aiDialogTestFailed(String error) {
    return 'Failed: $error';
  }

  @override
  String get aiSaveProvider => 'Save provider';

  @override
  String get aiSaveProviderMissing =>
      'Name, base URL, and default model are required';

  @override
  String get polishStyleSmart => 'Smart Polish';

  @override
  String get polishStyleProfessional => 'Professional';

  @override
  String get polishStyleCasual => 'Casual';

  @override
  String get polishStyleSummarize => 'Summarize';

  @override
  String get polishTitle => 'AI Polish';

  @override
  String get polishEmptyInput => 'Provide text to polish or summarize first';

  @override
  String get polishCopied => 'Copied polished text to clipboard';

  @override
  String get polishNoProviderTitle => 'No AI provider configured';

  @override
  String get polishNoProviderSubtitle =>
      'Add a provider in Settings or scan the desktop QR code';

  @override
  String get polishInsertBelow => 'Insert below';

  @override
  String get polishReplace => 'Replace';

  @override
  String polishGenerating(String style) {
    return 'Generating with $style...';
  }

  @override
  String polishReshaping(String style) {
    return 'Rewriting in $style style...';
  }

  @override
  String get polishFailedTitle => 'Polish request failed';

  @override
  String get polishIdleHint => 'Choose a style above to start';

  @override
  String get qrNoCamera =>
      'No camera detected. Import from gallery or paste code instead.';

  @override
  String qrCameraInitFailed(String error) {
    return 'Camera init failed: $error';
  }

  @override
  String qrPreviewFailed(String error) {
    return 'Unable to start camera preview: $error';
  }

  @override
  String get qrNotFoundInImage =>
      'No valid QR code found in the selected image';

  @override
  String qrReadImageFailed(String error) {
    return 'Failed to read QR image: $error';
  }

  @override
  String get qrTitle => 'Scan desktop config QR';

  @override
  String get qrTorchTooltip => 'Flashlight';

  @override
  String get qrSwitchCameraTooltip => 'Switch camera';

  @override
  String get qrUnavailableTitle => 'Camera unavailable';

  @override
  String get qrUnavailableSubtitle =>
      'Pick an image from gallery or paste from clipboard below';

  @override
  String get qrGuide => 'Point at desktop Settings -> Mobile Sync QR code';

  @override
  String get qrScanningImage => 'Scanning...';

  @override
  String get qrPickGallery => 'From gallery';

  @override
  String get qrPasteConfig => 'Paste code';

  @override
  String get updateCopyNotice =>
      'Could not open browser. Download link copied to clipboard.';

  @override
  String get updateReleaseLinkCopied =>
      'GitHub release URL copied to clipboard';

  @override
  String get updateUpToDateTitle => 'Up to date';

  @override
  String get updateUpToDateSubtitle =>
      'No updates available. You are running the latest version.';

  @override
  String get updateNewVersionTitle => 'Update available';

  @override
  String updateCurrentVersion(String version) {
    return 'Current: v$version';
  }

  @override
  String updatePackageSize(String size) {
    return 'Size: $size';
  }

  @override
  String get updateDownloading => 'Downloading';

  @override
  String updateDownloadingProgress(String received, String total) {
    return 'Downloading APK ($received / $total)';
  }

  @override
  String updateDownloadingBytes(String received) {
    return 'Downloading APK ($received)';
  }

  @override
  String get updateWaitingPermission =>
      'Download complete. Allow \"Install unknown apps\" in system settings, then return and tap Continue Install.';

  @override
  String get updateReadyToInstall =>
      'Installer launched. Tap Reinstall below if it did not appear.';

  @override
  String get updateNotesHeader => 'Release notes';

  @override
  String get updateNotesEmpty => 'Performance improvements and bug fixes.';

  @override
  String get updateCancelDownload => 'Cancel';

  @override
  String get updatePermissionSettings => 'Permissions';

  @override
  String get updateContinueInstall => 'Continue Install';

  @override
  String get updateReinstall => 'Reinstall';

  @override
  String get updateBrowser => 'Browser';

  @override
  String get updateRetryDownload => 'Retry';

  @override
  String get updateOpenReleasePage => 'Releases';

  @override
  String get updateCopyReleaseUrlTooltip => 'Copy release URL';

  @override
  String get updateViewInBrowserTooltip => 'Open in browser';

  @override
  String updateNowWithSize(String size) {
    return 'Update ($size)';
  }

  @override
  String get updateNow => 'Download Update';

  @override
  String get updateGoToReleases => 'Open Releases';

  @override
  String get s3E2eeLabel => 'E2EE Passphrase (optional)';

  @override
  String get s3E2eeHint =>
      'Leave empty for plaintext; keep it set to avoid uploading unencrypted notes';

  @override
  String syncOkSummary(int uploaded, int downloaded, int conflicts) {
    return 'Sync complete: $uploaded uploaded, $downloaded downloaded, $conflicts conflicts';
  }

  @override
  String syncOkTargetReset(int uploaded, int downloaded, int conflicts) {
    return 'Sync target changed, baseline reset · $uploaded uploaded, $downloaded downloaded, $conflicts conflicts';
  }

  @override
  String get editorUnsavedTitle => 'Discard unsaved changes?';

  @override
  String get editorUnsavedBody => 'Going back will discard your edits.';

  @override
  String get editorDiscard => 'Discard';

  @override
  String get editorKeepEditing => 'Keep editing';

  @override
  String get editorSaveAndExit => 'Save & exit';

  @override
  String get editorDraftFoundTitle => 'Unsaved draft found';

  @override
  String get editorDraftFoundBody =>
      'You left this note with unsaved edits earlier. Restore the draft?';

  @override
  String get editorDraftRestore => 'Restore';

  @override
  String get editorDraftDiscard => 'Discard draft';

  @override
  String get editorExternalConflictTitle => 'Note changed on disk';

  @override
  String get editorExternalConflictBody =>
      'This note was modified externally or by sync while you were editing. Overwriting will discard those changes.';

  @override
  String get editorOverwrite => 'Keep mine & overwrite';

  @override
  String get editorReloadDisk => 'Reload disk version';

  @override
  String get noteReadOnlyNonUtf8 =>
      'This file is not valid UTF-8 and is opened read-only to avoid corrupting the original bytes.';

  @override
  String readerImageMissing(String path) {
    return 'Image not found: $path';
  }

  @override
  String get vaultCreateFailed =>
      'Cannot create note (a note with this name may already exist)';

  @override
  String get encCardTitle => 'Encrypted content block';

  @override
  String get encCardSubtitle =>
      'Argon2id + XChaCha20 · Tap to unlock and view or edit';

  @override
  String get encCardUnlockBtn => 'Unlock';

  @override
  String get encUnlockTitle => 'Unlock encrypted block';

  @override
  String get encUnlockPassHint => 'Enter passphrase';

  @override
  String get encUnlockVerifying => 'Verifying…';

  @override
  String encUnlockFailed(String error) {
    return 'Unlock failed: $error';
  }

  @override
  String get encViewTitle => 'Decrypted content (RAM only)';

  @override
  String get encViewSubtitle =>
      'Automatically closes when app moves to background';

  @override
  String get encViewSaveBtn => 'Save & re-encrypt';

  @override
  String get encViewDecryptPermBtn => 'Decrypt permanently';

  @override
  String get encViewCopyBtn => 'Copy text';

  @override
  String get encViewCopied => 'Decrypted text copied';

  @override
  String get encViewSaved => 'Saved and re-encrypted';

  @override
  String get encViewDecrypted => 'Permanently decrypted to plaintext';

  @override
  String get encCreateTitle => 'Encrypt content block';

  @override
  String get encCreateTextLabel => 'Text to encrypt';

  @override
  String get encCreateTextHint => 'Enter private text to protect…';

  @override
  String get encCreatePassHint => 'Enter passphrase';

  @override
  String get encCreateConfirmHint => 'Confirm passphrase';

  @override
  String get encCreatePassEmpty => 'Passphrase cannot be empty';

  @override
  String get encCreatePassMismatch => 'Passphrases do not match';

  @override
  String get encCreateTextEmpty => 'Please enter content to encrypt';

  @override
  String get encCreateIrrecoverableWarn =>
      'Remember this passphrase: Jiyue never stores it locally. If forgotten, the encrypted content cannot be recovered.';

  @override
  String get encCreateBtn => 'Encrypt & insert';

  @override
  String get encCreateSuccess => 'Content block encrypted';

  @override
  String get encEditorToolLabel => 'Encrypt';

  @override
  String get encEditorMenuLabel => 'Encrypt selection';

  @override
  String get lanUnlockTitle => 'Unlock Desktop Jiyue?';

  @override
  String get lanUnlockSubtitle =>
      'One-time LAN token. Confirming unlocks desktop immediately and invalidates this link.';

  @override
  String lanUnlockHost(String host) {
    return 'Target: $host';
  }

  @override
  String get lanUnlockConfirmBtn => 'Confirm unlock';

  @override
  String get lanUnlockSuccess => 'Unlock confirmation sent to desktop Jiyue';

  @override
  String lanUnlockFailed(String error) {
    return 'Unlock request failed: $error';
  }

  @override
  String get graphTitle => 'Knowledge Graph';

  @override
  String get graphLocalTitle => 'Local Graph';

  @override
  String get graphModeGlobal => 'Global';

  @override
  String get graphModeLocal => 'Local';

  @override
  String get graphDepth1 => '1 hop';

  @override
  String get graphDepth2 => '2 hops';

  @override
  String get graphFilterTooltip => 'Filter & options';

  @override
  String get graphSearchHint => 'Filter nodes by title or tag…';

  @override
  String get graphTagAll => 'All tags';

  @override
  String get graphShowIsolated => 'Show isolated notes';

  @override
  String get graphShowIsolatedSub => 'Include notes without links';

  @override
  String graphStats(int nodes, int edges) {
    return '$nodes nodes · $edges links';
  }

  @override
  String get graphEmptyTitle => 'No graph nodes to display';

  @override
  String get graphEmptySubtitle =>
      'Connect notes with [[wikilinks]] or adjust your filters';

  @override
  String get graphZoomInTooltip => 'Zoom in';

  @override
  String get graphZoomOutTooltip => 'Zoom out';

  @override
  String get graphFitTooltip => 'Fit view';

  @override
  String graphNodeLinksCount(int count) {
    return '$count links';
  }

  @override
  String get graphOpenNote => 'Open note';

  @override
  String get graphFocusLocal => 'Local graph';

  @override
  String get graphResetGlobal => 'View global graph';

  @override
  String get vaultGraphTooltip => 'Knowledge graph';

  @override
  String get drawerGraph => 'Knowledge Graph';

  @override
  String get readerOpenLocalGraph => 'View local graph';
}
