import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:url_launcher/url_launcher.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../l10n/locale_provider.dart';
import '../services/update_service.dart';
import '../theme/jiyue_theme.dart';
import '../theme/theme_provider.dart';
import 'ai_config_sheet.dart';
import 'jiyue_controls.dart';
import 'jiyue_icon.dart';
import 'memos_config_sheet.dart';
import 's3_config_sheet.dart';
import 'update_dialog.dart';
import 'vault_actions.dart';
import 'vault_switcher_sheet.dart';

class SettingsModalSheet extends StatefulWidget {
  final ThemeProvider themeProvider;
  final LocaleProvider? localeProvider;
  final VaultService vaultService;
  final int noteCount;

  const SettingsModalSheet({
    super.key,
    required this.themeProvider,
    this.localeProvider,
    required this.vaultService,
    required this.noteCount,
  });

  @override
  State<SettingsModalSheet> createState() => _SettingsModalSheetState();
}

class _SettingsModalSheetState extends State<SettingsModalSheet> {
  bool _checkingUpdate = false;
  String _installedVersion = currentAppVersion;
  String? _updateMessage;
  bool _updateIsError = false;

  @override
  void initState() {
    super.initState();
    _loadInstalledVersion();
  }

  Future<void> _loadInstalledVersion() async {
    final version = await UpdateService.getInstalledVersion();
    if (mounted && version != _installedVersion) {
      setState(() => _installedVersion = version);
    }
  }

  Future<void> _openReleasesPage() async {
    final uri = Uri.parse(
      'https://github.com/$defaultRepoOwner/$defaultRepoName/releases/latest',
    );
    try {
      final launched = await launchUrl(
        uri,
        mode: LaunchMode.externalApplication,
      );
      if (!launched && mounted) {
        Clipboard.setData(ClipboardData(text: uri.toString()));
        setState(() {
          _updateMessage = AppLocalizations.of(context).settingsReleaseLinkCopied;
          _updateIsError = false;
        });
      }
    } catch (_) {
      if (mounted) {
        Clipboard.setData(ClipboardData(text: uri.toString()));
        setState(() {
          _updateMessage = AppLocalizations.of(context).settingsReleaseLinkCopied;
          _updateIsError = false;
        });
      }
    }
  }

  Future<void> _checkUpdate() async {
    final l10n = AppLocalizations.of(context);
    setState(() {
      _checkingUpdate = true;
      _updateMessage = null;
      _updateIsError = false;
    });
    try {
      final res =
          await UpdateService.checkUpdate(currentVersion: _installedVersion);
      if (!mounted) return;
      setState(() => _checkingUpdate = false);
      if (!res.hasUpdate) {
        setState(() {
          _updateMessage = l10n.settingsAlreadyLatest(res.currentVersion);
          _updateIsError = false;
        });
        return;
      }
      UpdateDialog.show(
        context,
        result: res,
        themeProvider: widget.themeProvider,
      );
    } catch (e) {
      if (!mounted) return;
      final msg = e.toString().replaceFirst('Exception: ', '');
      setState(() {
        _checkingUpdate = false;
        _updateMessage = l10n.settingsCheckUpdateFailed(msg);
        _updateIsError = true;
      });
    }
  }

  String _syncSummaryText(AppLocalizations l10n) {
    final parts = <String>[];
    if (widget.vaultService.s3Config != null) {
      parts.add('S3 (${widget.vaultService.s3Config!.bucket})');
    } else if (widget.vaultService.webdavConfig != null) {
      parts.add('WebDAV');
    }
    if (widget.vaultService.aiConfig != null) {
      parts.add(
        l10n.settingsSummaryAi(widget.vaultService.aiConfig!.providers.length),
      );
    }
    if (widget.vaultService.memosConfig != null) {
      parts.add(l10n.settingsSummaryMemos);
    }
    return parts.isEmpty
        ? l10n.settingsImportSummaryNone
        : l10n.settingsImportSummary(parts.join(' · '));
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final aiConfig = widget.vaultService.aiConfig;
    final activeProvider =
        (aiConfig != null && aiConfig.providers.isNotEmpty)
            ? aiConfig.providers.firstWhere(
                (p) => p.id == aiConfig.activeChat,
                orElse: () => aiConfig.providers.first,
              )
            : null;
    final activeVault = widget.vaultService.activeVault;
    final s3Config = widget.vaultService.s3Config;
    final davConfig = widget.vaultService.webdavConfig;
    final memosConfig = widget.vaultService.memosConfig;

    return JiyueModalSheet(
      colors: colors,
      icon: 'settings',
      title: l10n.settingsTitle,
      subtitle: l10n.settingsSubtitle,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // 顶部状态总览横幅（与桌面端 status_banner 一致）
          JiyueStatusBanner(
            colors: colors,
            icon: (activeVault?.hasRemoteSync ?? false) ? 'cloud' : 'folder',
            title: widget.vaultService.vaultName,
            subtitle: _syncSummaryText(l10n),
            tone: (activeVault?.hasRemoteSync ?? false)
                ? JiyueBadgeTone.ok
                : JiyueBadgeTone.accent,
            trailing: JiyueBadge(
              colors: colors,
              label: activeVault != null
                  ? l10n.settingsVaultBadge(
                      localizedSyncBadgeLabel(l10n, activeVault),
                      widget.noteCount,
                    )
                  : l10n.settingsVaultNotOpen,
              tone: (activeVault?.hasRemoteSync ?? false)
                  ? JiyueBadgeTone.ok
                  : JiyueBadgeTone.neutral,
            ),
          ),
          const SizedBox(height: 14),

          // 一、主题外观切换
          JiyueSectionHeader(
            colors: colors,
            title: l10n.settingsThemeSection,
          ),
          ...JiyueThemeColors.allThemes.map((theme) {
            final isSelected = theme.id == widget.themeProvider.themeId;
            return JiyueSectionCard(
              colors: colors,
              active: isSelected,
              margin: const EdgeInsets.only(bottom: 8),
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
              onTap: () {
                widget.themeProvider.setTheme(theme.id);
                setState(() {});
              },
              child: Row(
                children: [
                  Container(
                    width: 40,
                    height: 32,
                    padding: const EdgeInsets.all(4),
                    decoration: BoxDecoration(
                      color: theme.canvas,
                      borderRadius: BorderRadius.circular(JiyueTokens.radiusSm),
                      border: Border.all(color: theme.border, width: 1),
                    ),
                    child: Row(
                      children: [
                        Container(
                          width: 4,
                          height: double.infinity,
                          decoration: BoxDecoration(
                            color: theme.accent,
                            borderRadius: BorderRadius.circular(
                              JiyueTokens.radiusPill,
                            ),
                          ),
                        ),
                        const SizedBox(width: 3),
                        Expanded(
                          child: Container(
                            decoration: BoxDecoration(
                              color: theme.surface,
                              borderRadius: BorderRadius.circular(
                                JiyueTokens.radiusSm,
                              ),
                              border: Border.all(
                                color: theme.borderSubtle,
                                width: 1,
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          localizedThemeName(l10n, theme.id),
                          style: TextStyle(
                            fontSize: JiyueTokens.fontBase,
                            fontWeight: FontWeight.w600,
                            color: colors.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 2),
                        Text(
                          localizedThemeDescription(l10n, theme.id),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: JiyueTokens.fontXs,
                            color: colors.textMuted,
                          ),
                        ),
                      ],
                    ),
                  ),
                  if (isSelected) ...[
                    const SizedBox(width: 8),
                    JiyueBadge(
                      colors: colors,
                      label: l10n.settingsThemeActive,
                      tone: JiyueBadgeTone.accent,
                      icon: 'check',
                    ),
                  ],
                ],
              ),
            );
          }),

          if (widget.localeProvider != null) ...[
            const SizedBox(height: 12),
            JiyueSectionHeader(
              colors: colors,
              title: l10n.languageSectionTitle,
            ),
            JiyueSectionCard(
              colors: colors,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    l10n.languageSystemDesc,
                    style: TextStyle(
                      fontSize: JiyueTokens.fontXs,
                      color: colors.textMuted,
                    ),
                  ),
                  const SizedBox(height: 10),
                  JiyueSegmented(
                    colors: colors,
                    fullWidth: true,
                    selectedIndex: switch (widget.localeProvider!.mode) {
                      AppLocaleMode.system => 0,
                      AppLocaleMode.zh => 1,
                      AppLocaleMode.en => 2,
                    },
                    items: [
                      (l10n.languageSystem, null),
                      (l10n.languageZh, null),
                      (l10n.languageEn, null),
                    ],
                    onChanged: (idx) {
                      final next = switch (idx) {
                        1 => AppLocaleMode.zh,
                        2 => AppLocaleMode.en,
                        _ => AppLocaleMode.system,
                      };
                      widget.localeProvider!.setMode(next);
                      setState(() {});
                    },
                  ),
                ],
              ),
            ),
          ],

          const SizedBox(height: 12),

          // 二、当前笔记库（多库管理入口）
          JiyueSectionHeader(
            colors: colors,
            title: l10n.settingsVaultsSection(widget.vaultService.vaults.length),
          ),
          JiyueSectionCard(
            colors: colors,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    JiyueIcon('folder', color: colors.accent, size: 17),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        widget.vaultService.vaultName,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontMd,
                          fontWeight: FontWeight.w600,
                          color: colors.textPrimary,
                        ),
                      ),
                    ),
                    const SizedBox(width: 8),
                    JiyueBadge(
                      colors: colors,
                      label: activeVault != null
                          ? l10n.settingsVaultBadge(
                              localizedSyncBadgeLabel(l10n, activeVault),
                              widget.noteCount,
                            )
                          : l10n.settingsVaultNotOpen,
                      tone: (activeVault?.hasRemoteSync ?? false)
                          ? JiyueBadgeTone.ok
                          : JiyueBadgeTone.neutral,
                    ),
                  ],
                ),
                if (widget.vaultService.vaultPath.isNotEmpty) ...[
                  const SizedBox(height: 8),
                  Text(
                    widget.vaultService.vaultPath,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: JiyueTokens.fontXs,
                      color: colors.textMuted,
                    ),
                  ),
                ],
                const SizedBox(height: 10),
                Row(
                  children: [
                    Expanded(
                      child: JiyueButton(
                        colors: colors,
                        label: l10n.settingsSwitchManage,
                        icon: 'selector',
                        kind: JiyueButtonKind.primary,
                        size: JiyueControlSize.xs,
                        expand: true,
                        onPressed: () async {
                          await VaultSwitcherSheet.show(
                            context,
                            vaultService: widget.vaultService,
                            colors: colors,
                          );
                          if (mounted) setState(() {});
                        },
                      ),
                    ),
                    if (widget.vaultService.vaultPath.isNotEmpty) ...[
                      const SizedBox(width: 8),
                      JiyueButton(
                        colors: colors,
                        label: l10n.settingsCopyPath,
                        icon: 'copy',
                        kind: JiyueButtonKind.secondary,
                        size: JiyueControlSize.xs,
                        onPressed: () {
                          Clipboard.setData(
                            ClipboardData(text: widget.vaultService.vaultPath),
                          );
                          ScaffoldMessenger.of(context).showSnackBar(
                            SnackBar(content: Text(l10n.settingsPathCopied)),
                          );
                        },
                      ),
                    ],
                  ],
                ),
              ],
            ),
          ),

          const SizedBox(height: 16),

          // 三、跨端快捷配置导入
          JiyueSectionHeader(
            colors: colors,
            title: l10n.settingsImportSection,
            trailing: JiyueBadge(
              colors: colors,
              label: l10n.settingsImportBadge,
              tone: JiyueBadgeTone.accent,
            ),
          ),
          JiyueSectionCard(
            colors: colors,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  l10n.settingsImportDesc,
                  style: TextStyle(
                    fontSize: JiyueTokens.fontSm,
                    color: colors.textSecondary,
                    height: 1.4,
                  ),
                ),
                const SizedBox(height: 10),
                Row(
                  children: [
                    Expanded(
                      child: JiyueButton(
                        colors: colors,
                        label: l10n.settingsScanImport,
                        icon: 'qrcode',
                        kind: JiyueButtonKind.primary,
                        size: JiyueControlSize.sm,
                        expand: true,
                        onPressed: () async {
                          final ok = await VaultActions.importFromQrOrJsonFlow(
                            context,
                            vaultService: widget.vaultService,
                            colors: colors,
                            fromScanner: true,
                            allowUpdateCurrent: true,
                          );
                          if (ok && mounted) setState(() {});
                        },
                      ),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: JiyueButton(
                        colors: colors,
                        label: l10n.settingsPasteCode,
                        icon: 'copy',
                        kind: JiyueButtonKind.secondary,
                        size: JiyueControlSize.sm,
                        expand: true,
                        onPressed: () async {
                          final ok = await VaultActions.importFromQrOrJsonFlow(
                            context,
                            vaultService: widget.vaultService,
                            colors: colors,
                            fromScanner: false,
                            allowUpdateCurrent: true,
                          );
                          if (ok && mounted) setState(() {});
                        },
                      ),
                    ),
                  ],
                ),
                if (s3Config != null ||
                    davConfig != null ||
                    aiConfig != null ||
                    memosConfig != null) ...[
                  JiyueDivider(
                    colors: colors,
                    margin: const EdgeInsets.symmetric(vertical: 10),
                  ),
                  JiyueBanner(
                    colors: colors,
                    tone: JiyueBadgeTone.ok,
                    icon: 'check',
                    message: _syncSummaryText(l10n),
                  ),
                ],
              ],
            ),
          ),

          const SizedBox(height: 16),

          // 四、AI 助手
          JiyueSectionHeader(
            colors: colors,
            title: l10n.settingsAiSection,
          ),
          JiyueSectionCard(
            colors: colors,
            child: Row(
              children: [
                Container(
                  width: 32,
                  height: 32,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: colors.accentSoft,
                    borderRadius: BorderRadius.circular(JiyueTokens.radiusSm),
                  ),
                  child: JiyueIcon('sparkles', color: colors.accent, size: 17),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        activeProvider != null
                            ? l10n.settingsAiDefault(activeProvider.name)
                            : l10n.settingsAiUnconfigured,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontBase,
                          fontWeight: FontWeight.w600,
                          color: colors.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        activeProvider != null
                            ? l10n.settingsAiModel(activeProvider.chatModel)
                            : l10n.settingsAiAddHint,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontXs,
                          color: colors.textMuted,
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(width: 8),
                JiyueButton(
                  colors: colors,
                  label: activeProvider != null ? l10n.commonManage : l10n.commonConfigure,
                  kind: JiyueButtonKind.secondary,
                  size: JiyueControlSize.sm,
                  onPressed: () async {
                    await AiConfigSheet.show(
                      context,
                      vaultService: widget.vaultService,
                      colors: colors,
                    );
                    if (mounted) setState(() {});
                  },
                ),
              ],
            ),
          ),

          const SizedBox(height: 16),

          // 五、当前库云端同步
          JiyueSectionHeader(
            colors: colors,
            title: l10n.settingsSyncSection,
          ),
          JiyueSectionCard(
            colors: colors,
            child: Row(
              children: [
                Container(
                  width: 32,
                  height: 32,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: colors.accentSoft,
                    borderRadius: BorderRadius.circular(JiyueTokens.radiusSm),
                  ),
                  child: JiyueIcon('link', color: colors.accent, size: 17),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        s3Config != null
                            ? l10n.settingsSyncS3Bucket(s3Config.bucket)
                            : (davConfig != null
                                ? 'WebDAV: ${davConfig.endpoint}'
                                : l10n.settingsSyncLocal),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontBase,
                          fontWeight: FontWeight.w600,
                          color: colors.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        s3Config != null
                            ? l10n.settingsSyncPrefix(
                                s3Config.rootPrefix.isEmpty
                                    ? l10n.settingsSyncBucketRoot
                                    : s3Config.rootPrefix,
                              )
                            : (davConfig != null
                                ? l10n.settingsSyncDavRoot(
                                    davConfig.root.isEmpty ? '/' : davConfig.root,
                                  )
                                : l10n.settingsSyncAddHint),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontXs,
                          color: colors.textMuted,
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(width: 8),
                JiyueButton(
                  colors: colors,
                  label: (s3Config != null || davConfig != null)
                      ? l10n.commonManage
                      : l10n.commonConfigure,
                  kind: JiyueButtonKind.secondary,
                  size: JiyueControlSize.sm,
                  onPressed: widget.vaultService.hasActiveVault
                      ? () async {
                          await S3ConfigSheet.show(
                            context,
                            vaultService: widget.vaultService,
                            colors: colors,
                          );
                          if (mounted) setState(() {});
                        }
                      : null,
                ),
              ],
            ),
          ),

          const SizedBox(height: 16),

          // 六、Memos 速记
          JiyueSectionHeader(
            colors: colors,
            title: l10n.settingsMemosSection,
          ),
          JiyueSectionCard(
            colors: colors,
            child: Row(
              children: [
                Container(
                  width: 32,
                  height: 32,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: colors.accentSoft,
                    borderRadius: BorderRadius.circular(JiyueTokens.radiusSm),
                  ),
                  child: JiyueIcon('calendar', color: colors.accent, size: 17),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        memosConfig != null
                            ? l10n.settingsMemosEndpoint(memosConfig.endpoint)
                            : l10n.settingsMemosUnconfigured,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontBase,
                          fontWeight: FontWeight.w600,
                          color: colors.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        memosConfig != null
                            ? l10n.settingsMemosSavedHint
                            : l10n.settingsMemosAddHint,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontXs,
                          color: colors.textMuted,
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(width: 8),
                JiyueButton(
                  colors: colors,
                  label: memosConfig != null ? l10n.commonManage : l10n.commonConfigure,
                  kind: JiyueButtonKind.secondary,
                  size: JiyueControlSize.sm,
                  onPressed: () async {
                    await MemosConfigSheet.show(
                      context,
                      vaultService: widget.vaultService,
                      colors: colors,
                    );
                    if (mounted) setState(() {});
                  },
                ),
              ],
            ),
          ),

          const SizedBox(height: 16),

          // 七、版本与更新
          JiyueSectionHeader(
            colors: colors,
            title: kIsFossBuild
                ? l10n.settingsAboutSection
                : l10n.settingsUpdateSection,
          ),
          JiyueSectionCard(
            colors: colors,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Container(
                      width: 32,
                      height: 32,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: colors.accentSoft,
                        borderRadius: BorderRadius.circular(
                          JiyueTokens.radiusSm,
                        ),
                      ),
                      child: JiyueIcon(
                        kIsFossBuild ? 'info-circle' : 'download',
                        color: colors.accent,
                        size: 17,
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            l10n.appMobileTitle,
                            style: TextStyle(
                              fontSize: JiyueTokens.fontBase,
                              fontWeight: FontWeight.w600,
                              color: colors.textPrimary,
                            ),
                          ),
                          const SizedBox(height: 2),
                          Text(
                            kIsFossBuild
                                ? l10n.settingsVersionFoss(_installedVersion)
                                : l10n.settingsVersion(_installedVersion),
                            style: TextStyle(
                              fontSize: JiyueTokens.fontXs,
                              color: colors.textMuted,
                            ),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 8),
                    if (kIsFossBuild)
                      JiyueButton(
                        colors: colors,
                        label: l10n.settingsOpenReleases,
                        icon: 'link',
                        kind: JiyueButtonKind.secondary,
                        size: JiyueControlSize.sm,
                        onPressed: _openReleasesPage,
                      )
                    else
                      JiyueButton(
                        colors: colors,
                        label: _checkingUpdate
                            ? l10n.settingsCheckingUpdate
                            : l10n.settingsCheckUpdate,
                        icon: 'refresh',
                        loading: _checkingUpdate,
                        kind: JiyueButtonKind.primary,
                        size: JiyueControlSize.sm,
                        onPressed: _checkingUpdate ? null : _checkUpdate,
                      ),
                  ],
                ),
                if (_updateMessage != null) ...[
                  JiyueDivider(
                    colors: colors,
                    margin: const EdgeInsets.symmetric(vertical: 10),
                  ),
                  JiyueBanner(
                    colors: colors,
                    tone: _updateIsError
                        ? JiyueBadgeTone.danger
                        : JiyueBadgeTone.ok,
                    icon: _updateIsError ? 'alert-triangle' : 'check',
                    message: _updateMessage!,
                  ),
                  if (_updateIsError) ...[
                    const SizedBox(height: 8),
                    Align(
                      alignment: Alignment.centerRight,
                      child: JiyueButton(
                        colors: colors,
                        label: l10n.settingsOpenInBrowser,
                        icon: 'link',
                        kind: JiyueButtonKind.secondary,
                        size: JiyueControlSize.xs,
                        onPressed: _openReleasesPage,
                      ),
                    ),
                  ],
                ],
              ],
            ),
          ),

          const SizedBox(height: 8),
        ],
      ),
    );
  }
}
