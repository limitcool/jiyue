import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_markdown/flutter_markdown.dart';
import 'package:url_launcher/url_launcher.dart';
import '../l10n/app_localizations.dart';
import '../services/update_service.dart';
import '../theme/jiyue_theme.dart';
import '../theme/theme_provider.dart';
import 'jiyue_controls.dart';

enum _UpdateStage {
  idle,
  downloading,
  readyToInstall,
  waitingPermission,
  error,
}

class UpdateDialog extends StatefulWidget {
  final UpdateCheckResult result;
  final ThemeProvider themeProvider;

  const UpdateDialog({
    super.key,
    required this.result,
    required this.themeProvider,
  });

  static Future<void> show(
    BuildContext context, {
    required UpdateCheckResult result,
    required ThemeProvider themeProvider,
  }) {
    return showDialog(
      context: context,
      builder: (_) =>
          UpdateDialog(result: result, themeProvider: themeProvider),
    );
  }

  @override
  State<UpdateDialog> createState() => _UpdateDialogState();
}

class _UpdateDialogState extends State<UpdateDialog> {
  _UpdateStage _stage = _UpdateStage.idle;
  int _receivedBytes = 0;
  int _totalBytes = 0;
  String? _downloadedApkPath;
  String? _errorMessage;
  UpdateDownloadToken? _downloadToken;

  @override
  void dispose() {
    _downloadToken?.cancel();
    super.dispose();
  }

  Future<void> _startInAppDownload() async {
    final token = UpdateDownloadToken();
    setState(() {
      _downloadToken = token;
      _stage = _UpdateStage.downloading;
      _receivedBytes = 0;
      _totalBytes = widget.result.apkAsset?.size ?? 0;
      _errorMessage = null;
    });

    try {
      final file = await UpdateService.downloadApk(
        widget.result,
        cancelToken: token,
        onProgress: (received, total) {
          if (!mounted) return;
          setState(() {
            _receivedBytes = received;
            if (total > 0) _totalBytes = total;
          });
        },
      );
      if (!mounted) return;
      _downloadedApkPath = file.path;
      await _triggerInstall(file.path);
    } on UpdateCancelledException {
      if (!mounted) return;
      setState(() {
        _stage = _UpdateStage.idle;
        _downloadToken = null;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _stage = _UpdateStage.error;
        _downloadToken = null;
        _errorMessage = e.toString().replaceFirst('Exception: ', '');
      });
    }
  }

  Future<void> _triggerInstall(String filePath) async {
    try {
      final installResult = await UpdateService.installApk(filePath);
      if (!mounted) return;
      setState(() {
        _stage = installResult == ApkInstallResult.permissionRequired
            ? _UpdateStage.waitingPermission
            : _UpdateStage.readyToInstall;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _stage = _UpdateStage.error;
        _errorMessage = e.toString().replaceFirst('Exception: ', '');
      });
    }
  }

  Future<void> _launchExternalBrowser() async {
    final url = widget.result.apkAsset?.downloadUrl ?? widget.result.releaseUrl;
    final uri = Uri.parse(url);
    try {
      final launched =
          await launchUrl(uri, mode: LaunchMode.externalApplication);
      if (!launched && mounted) {
        _copyUrlWithNotice(url);
      }
    } catch (_) {
      if (mounted) {
        _copyUrlWithNotice(url);
      }
    }
  }

  void _copyUrlWithNotice(String url) {
    Clipboard.setData(ClipboardData(text: url));
    setState(() {
      _errorMessage = AppLocalizations.of(context).updateCopyNotice;
      if (_stage == _UpdateStage.idle) {
        _stage = _UpdateStage.error;
      }
    });
  }

  void _copyReleaseUrl() {
    Clipboard.setData(ClipboardData(text: widget.result.releaseUrl));
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(AppLocalizations.of(context).updateReleaseLinkCopied),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final result = widget.result;

    if (!result.hasUpdate) {
      return JiyueDialog(
        colors: colors,
        icon: 'check',
        title: l10n.updateUpToDateTitle,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              '${l10n.appTitle} Mobile (v${result.currentVersion})',
              style: TextStyle(
                fontSize: JiyueTokens.fontMd,
                fontWeight: FontWeight.w600,
                color: colors.textPrimary,
              ),
            ),
            const SizedBox(height: 6),
            Text(
              l10n.updateUpToDateSubtitle,
              style: TextStyle(
                fontSize: JiyueTokens.fontSm,
                color: colors.textMuted,
                height: 1.4,
              ),
            ),
          ],
        ),
        actions: [
          JiyueButton(
            colors: colors,
            label: l10n.commonConfirm,
            kind: JiyueButtonKind.primary,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(context).pop(),
          ),
        ],
      );
    }

    final apk = result.apkAsset;
    final sizeStr = apk != null && apk.size > 0
        ? UpdateService.formatFileSize(apk.size)
        : null;
    final progressValue =
        _totalBytes > 0 ? (_receivedBytes / _totalBytes).clamp(0.0, 1.0) : null;
    final percentText = progressValue != null
        ? '${(progressValue * 100).round()}%'
        : l10n.updateDownloading;

    return PopScope(
      canPop: _stage != _UpdateStage.downloading,
      child: JiyueDialog(
        colors: colors,
        icon: 'sparkles',
        title: l10n.updateNewVersionTitle,
        badge: JiyueBadge(
          colors: colors,
          label: 'v${result.latestVersion}',
          tone: JiyueBadgeTone.accent,
        ),
        content: ConstrainedBox(
          constraints: BoxConstraints(
            maxHeight: MediaQuery.of(context).size.height * 0.52,
          ),
          child: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                JiyueSectionCard(
                  colors: colors,
                  padding:
                      const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      Text(
                        l10n.updateCurrentVersion(result.currentVersion),
                        style: TextStyle(
                          fontSize: JiyueTokens.fontXs,
                          color: colors.textMuted,
                        ),
                      ),
                      if (sizeStr != null)
                        Text(
                          l10n.updatePackageSize(sizeStr),
                          style: TextStyle(
                            fontSize: JiyueTokens.fontXs,
                            fontWeight: FontWeight.w600,
                            color: colors.textPrimary,
                          ),
                        ),
                    ],
                  ),
                ),
                if (_stage == _UpdateStage.downloading) ...[
                  const SizedBox(height: 10),
                  JiyueSectionCard(
                    colors: colors,
                    padding: const EdgeInsets.all(10),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            Expanded(
                              child: Text(
                                _totalBytes > 0
                                    ? l10n.updateDownloadingProgress(
                                        UpdateService.formatFileSize(_receivedBytes),
                                        UpdateService.formatFileSize(_totalBytes),
                                      )
                                    : l10n.updateDownloadingBytes(
                                        UpdateService.formatFileSize(_receivedBytes),
                                      ),
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  fontSize: JiyueTokens.fontXs,
                                  fontWeight: FontWeight.w600,
                                  color: colors.textPrimary,
                                ),
                              ),
                            ),
                            const SizedBox(width: 6),
                            Text(
                              percentText,
                              style: TextStyle(
                                fontSize: JiyueTokens.fontXs,
                                fontWeight: FontWeight.w600,
                                color: colors.accent,
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                        ClipRRect(
                          borderRadius:
                              BorderRadius.circular(JiyueTokens.radiusPill),
                          child: LinearProgressIndicator(
                            value: progressValue,
                            minHeight: 6,
                            backgroundColor: colors.elevated,
                            color: colors.accent,
                          ),
                        ),
                      ],
                    ),
                  ),
                ] else if (_stage == _UpdateStage.waitingPermission) ...[
                  const SizedBox(height: 10),
                  JiyueBanner(
                    colors: colors,
                    tone: JiyueBadgeTone.warn,
                    icon: 'alert-triangle',
                    message: l10n.updateWaitingPermission,
                  ),
                ] else if (_stage == _UpdateStage.readyToInstall) ...[
                  const SizedBox(height: 10),
                  JiyueBanner(
                    colors: colors,
                    tone: JiyueBadgeTone.ok,
                    icon: 'check',
                    message: l10n.updateReadyToInstall,
                  ),
                ] else if (_stage == _UpdateStage.error &&
                    _errorMessage != null) ...[
                  const SizedBox(height: 10),
                  JiyueBanner(
                    colors: colors,
                    tone: JiyueBadgeTone.danger,
                    icon: 'alert-triangle',
                    message: _errorMessage!,
                  ),
                ],
                const SizedBox(height: 12),
                JiyueSectionHeader(
                  colors: colors,
                  title: l10n.updateNotesHeader,
                  padding: const EdgeInsets.only(bottom: 6),
                ),
                JiyueSectionCard(
                  colors: colors,
                  padding: const EdgeInsets.all(10),
                  child: result.releaseNotes.trim().isNotEmpty
                      ? MarkdownBody(
                          data: result.releaseNotes,
                          styleSheet: MarkdownStyleSheet.fromTheme(
                            Theme.of(context),
                          ).copyWith(
                            p: TextStyle(
                              fontSize: JiyueTokens.fontSm,
                              height: 1.5,
                              color: colors.textPrimary,
                            ),
                            h1: TextStyle(
                              fontSize: JiyueTokens.fontMd,
                              fontWeight: FontWeight.w600,
                              color: colors.textPrimary,
                            ),
                            h2: TextStyle(
                              fontSize: JiyueTokens.fontBase,
                              fontWeight: FontWeight.w600,
                              color: colors.textPrimary,
                            ),
                            h3: TextStyle(
                              fontSize: JiyueTokens.fontBase,
                              fontWeight: FontWeight.w600,
                              color: colors.textSecondary,
                            ),
                            strong: TextStyle(
                              fontWeight: FontWeight.w600,
                              color: colors.textPrimary,
                            ),
                            em: TextStyle(
                              fontStyle: FontStyle.italic,
                              color: colors.textSecondary,
                            ),
                            listBullet: TextStyle(
                              fontSize: JiyueTokens.fontSm,
                              color: colors.accent,
                            ),
                            code: TextStyle(
                              fontSize: JiyueTokens.fontXs,
                              color: colors.accent,
                              backgroundColor: colors.panel,
                              fontFamily: 'monospace',
                            ),
                            codeblockPadding: const EdgeInsets.all(8),
                            codeblockDecoration: BoxDecoration(
                              color: colors.panel,
                              borderRadius: BorderRadius.circular(
                                JiyueTokens.radiusMd,
                              ),
                              border: Border.all(
                                color: colors.borderSubtle,
                                width: 1,
                              ),
                            ),
                            blockquote: TextStyle(
                              fontSize: JiyueTokens.fontSm,
                              color: colors.textSecondary,
                            ),
                            blockquoteDecoration: BoxDecoration(
                              color: colors.panel,
                              border: Border(
                                left: BorderSide(
                                  color: colors.accent,
                                  width: 3,
                                ),
                              ),
                            ),
                            horizontalRuleDecoration: BoxDecoration(
                              border: Border(
                                top: BorderSide(
                                  color: colors.borderSubtle,
                                  width: 1,
                                ),
                              ),
                            ),
                          ),
                        )
                      : Text(
                          l10n.updateNotesEmpty,
                          style: TextStyle(
                            fontSize: JiyueTokens.fontSm,
                            color: colors.textMuted,
                          ),
                        ),
                ),
              ],
            ),
          ),
        ),
        actions: _buildActions(l10n, colors, apk, sizeStr),
      ),
    );
  }

  List<Widget> _buildActions(
    AppLocalizations l10n,
    JiyueThemeColors colors,
    ReleaseAsset? apk,
    String? sizeStr,
  ) {
    switch (_stage) {
      case _UpdateStage.downloading:
        return [
          Expanded(
            child: JiyueButton(
              colors: colors,
              label: l10n.updateCancelDownload,
              icon: 'x',
              kind: JiyueButtonKind.secondary,
              size: JiyueControlSize.sm,
              expand: true,
              onPressed: () => _downloadToken?.cancel(),
            ),
          ),
        ];

      case _UpdateStage.waitingPermission:
        return [
          JiyueButton(
            colors: colors,
            label: l10n.updatePermissionSettings,
            kind: JiyueButtonKind.secondary,
            size: JiyueControlSize.sm,
            onPressed: () => UpdateService.openInstallPermissionSettings(),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: JiyueButton(
              colors: colors,
              label: l10n.updateContinueInstall,
              icon: 'download',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              expand: true,
              onPressed: _downloadedApkPath != null
                  ? () => _triggerInstall(_downloadedApkPath!)
                  : null,
            ),
          ),
        ];

      case _UpdateStage.readyToInstall:
        return [
          JiyueButton(
            colors: colors,
            label: l10n.commonClose,
            kind: JiyueButtonKind.secondary,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(context).pop(),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: JiyueButton(
              colors: colors,
              label: l10n.updateReinstall,
              icon: 'download',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              expand: true,
              onPressed: _downloadedApkPath != null
                  ? () => _triggerInstall(_downloadedApkPath!)
                  : null,
            ),
          ),
        ];

      case _UpdateStage.error:
        return [
          JiyueButton(
            colors: colors,
            label: l10n.updateBrowser,
            icon: 'link',
            kind: JiyueButtonKind.secondary,
            size: JiyueControlSize.sm,
            onPressed: _launchExternalBrowser,
          ),
          const SizedBox(width: 8),
          Expanded(
            child: JiyueButton(
              colors: colors,
              label: apk != null ? l10n.updateRetryDownload : l10n.updateOpenReleasePage,
              icon: 'refresh',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              expand: true,
              onPressed: apk != null ? _startInAppDownload : _launchExternalBrowser,
            ),
          ),
        ];

      case _UpdateStage.idle:
        return [
          JiyueIconButton(
            colors: colors,
            icon: 'copy',
            tooltip: l10n.updateCopyReleaseUrlTooltip,
            onPressed: _copyReleaseUrl,
          ),
          const SizedBox(width: 6),
          JiyueIconButton(
            colors: colors,
            icon: 'link',
            tooltip: l10n.updateViewInBrowserTooltip,
            onPressed: _launchExternalBrowser,
          ),
          const SizedBox(width: 8),
          JiyueButton(
            colors: colors,
            label: l10n.commonLater,
            kind: JiyueButtonKind.secondary,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(context).pop(),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: JiyueButton(
              colors: colors,
              label: apk != null
                  ? (sizeStr != null ? l10n.updateNowWithSize(sizeStr) : l10n.updateNow)
                  : l10n.updateGoToReleases,
              icon: 'download',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              expand: true,
              onPressed: apk != null ? _startInAppDownload : _launchExternalBrowser,
            ),
          ),
        ];
    }
  }
}
