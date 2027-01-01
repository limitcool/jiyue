import 'dart:convert';
import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../models/exported_config.dart';
import '../services/enc_block_helper.dart';
import '../services/platform_bridge.dart';
import '../theme/jiyue_theme.dart';
import '../views/qr_scan_page.dart';
import 'jiyue_controls.dart';
import 'vault_switcher_sheet.dart';

/// Shared user flows for creating, mounting, and importing vaults.
class VaultActions {
  static Future<bool> createLocalVaultFlow(
    BuildContext context, {
    required VaultService vaultService,
    required JiyueThemeColors colors,
  }) async {
    final l10n = AppLocalizations.of(context);
    final ctrl = TextEditingController(text: l10n.vaultActionDefaultName);
    final name = await showDialog<String>(
      context: context,
      builder: (ctx) {
        return JiyueDialog(
          colors: colors,
          icon: 'folder-plus',
          title: l10n.vaultActionCreateTitle,
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              JiyueTextField(
                colors: colors,
                controller: ctrl,
                autofocus: true,
                label: l10n.vaultActionCreateLabel,
                hintText: l10n.vaultActionCreateHint,
                onSubmitted: (v) => Navigator.of(ctx).pop(v.trim()),
              ),
              const SizedBox(height: 10),
              Text(
                l10n.vaultActionCreateDesc,
                style: TextStyle(
                  fontSize: JiyueTokens.fontXs,
                  color: colors.textMuted,
                  height: 1.4,
                ),
              ),
            ],
          ),
          actions: [
            JiyueButton(
              colors: colors,
              label: l10n.commonCancel,
              kind: JiyueButtonKind.secondary,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop(null),
            ),
            const SizedBox(width: 8),
            JiyueButton(
              colors: colors,
              label: l10n.commonCreate,
              icon: 'check',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            ),
          ],
        );
      },
    );

    if (name == null || name.isEmpty) return false;
    await vaultService.createLocalVault(name);
    if (context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(l10n.vaultActionCreated(name))),
      );
    }
    return true;
  }

  static Future<bool> openExternalFolderFlow(
    BuildContext context, {
    required VaultService vaultService,
    required JiyueThemeColors colors,
  }) async {
    final l10n = AppLocalizations.of(context);
    final hasPerm = await PlatformBridge.hasStoragePermission();
    if (!hasPerm && context.mounted) {
      final grant = await showDialog<bool>(
        context: context,
        builder: (ctx) {
          return JiyueDialog(
            colors: colors,
            icon: 'folder-open',
            title: l10n.vaultActionPermTitle,
            content: Text(
              l10n.vaultActionPermContent,
              style: TextStyle(
                fontSize: JiyueTokens.fontBase,
                color: colors.textSecondary,
                height: 1.45,
              ),
            ),
            actions: [
              JiyueButton(
                colors: colors,
                label: l10n.commonCancel,
                kind: JiyueButtonKind.secondary,
                size: JiyueControlSize.sm,
                onPressed: () => Navigator.of(ctx).pop(false),
              ),
              const SizedBox(width: 8),
              JiyueButton(
                colors: colors,
                label: l10n.vaultActionPermGrant,
                icon: 'check',
                kind: JiyueButtonKind.primary,
                size: JiyueControlSize.sm,
                onPressed: () => Navigator.of(ctx).pop(true),
              ),
            ],
          );
        },
      );
      if (grant != true) return false;
      final granted = await PlatformBridge.requestStoragePermission();
      if (!granted && context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.vaultActionPermDenied)),
        );
        return false;
      }
    }

    String? pickedPath;
    String? pickerError;
    try {
      pickedPath = await PlatformBridge.pickDirectory();
    } on PlatformException catch (e) {
      pickerError = e.message;
    } catch (e) {
      pickerError = e.toString();
    }

    if ((pickedPath == null || pickedPath.isEmpty) && context.mounted) {
      pickedPath = await _promptManualFolderPath(
        context,
        colors: colors,
        warningText: pickerError,
      );
    }

    if (pickedPath == null || pickedPath.trim().isEmpty) return false;
    final profile = await vaultService.openExternalVault(pickedPath.trim());
    final notes = await vaultService.listNotes();
    if (context.mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(l10n.vaultActionOpened(profile.name, notes.length)),
        ),
      );
    }
    return true;
  }

  static Future<String?> _promptManualFolderPath(
    BuildContext context, {
    required JiyueThemeColors colors,
    String? warningText,
  }) {
    final l10n = AppLocalizations.of(context);
    final pathCtrl = TextEditingController();
    return showDialog<String>(
      context: context,
      builder: (ctx) {
        return JiyueDialog(
          colors: colors,
          icon: 'folder-open',
          title: l10n.vaultActionManualPathTitle,
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (warningText != null && warningText.isNotEmpty) ...[
                JiyueBanner(
                  colors: colors,
                  tone: JiyueBadgeTone.warn,
                  message: warningText,
                ),
                const SizedBox(height: 10),
              ],
              JiyueTextField(
                colors: colors,
                controller: pathCtrl,
                autofocus: true,
                label: l10n.vaultActionManualPathLabel,
                hintText: l10n.vaultActionManualPathHint,
                onSubmitted: (v) => Navigator.of(ctx).pop(v.trim()),
              ),
            ],
          ),
          actions: [
            JiyueButton(
              colors: colors,
              label: l10n.commonCancel,
              kind: JiyueButtonKind.secondary,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop(null),
            ),
            const SizedBox(width: 8),
            JiyueButton(
              colors: colors,
              label: l10n.vaultActionManualPathOpen,
              icon: 'check',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop(pathCtrl.text.trim()),
            ),
          ],
        );
      },
    );
  }

  static Future<bool> importFromQrOrJsonFlow(
    BuildContext context, {
    required VaultService vaultService,
    required JiyueThemeColors colors,
    bool fromScanner = true,
    bool allowUpdateCurrent = false,
  }) async {
    final l10n = AppLocalizations.of(context);
    String? rawPayload;
    if (fromScanner) {
      rawPayload = await Navigator.of(context).push<String>(
        MaterialPageRoute(
          builder: (_) => QrScanPage(colors: colors),
        ),
      );
    } else {
      final clip = await Clipboard.getData(Clipboard.kTextPlain);
      rawPayload = clip?.text?.trim();
      if ((rawPayload == null || rawPayload.isEmpty) && context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.commonClipboardEmpty)),
        );
        return false;
      }
    }

    if (rawPayload == null || rawPayload.trim().isEmpty || !context.mounted) {
      return false;
    }

    final lanUnlockUri = EncBlockHelper.parseLanUnlockUrl(rawPayload);
    if (lanUnlockUri != null) {
      await _showLanUnlockConfirmDialog(
        context,
        uri: lanUnlockUri,
        colors: colors,
      );
      return false;
    }

    ExportedConfig config;
    try {
      final json = jsonDecode(rawPayload.trim()) as Map<String, dynamic>;
      if (json['jiyue'] != 'config_export') {
        if (context.mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(content: Text(l10n.vaultActionInvalidConfig)),
          );
        }
        return false;
      }
      config = ExportedConfig.fromJson(json);
    } catch (e) {
      if (context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.vaultActionParseFailed(e.toString()))),
        );
      }
      return false;
    }

    return showImportPreviewSheet(
      context,
      config: config,
      vaultService: vaultService,
      colors: colors,
      allowUpdateCurrent: allowUpdateCurrent && vaultService.hasActiveVault,
    );
  }

  static Future<void> _showLanUnlockConfirmDialog(
    BuildContext context, {
    required Uri uri,
    required JiyueThemeColors colors,
  }) async {
    final l10n = AppLocalizations.of(context);
    var sending = false;
    String? errMsg;

    await showDialog<void>(
      context: context,
      barrierDismissible: true,
      builder: (ctx) {
        return StatefulBuilder(
          builder: (ctx, setDialogState) {
            return JiyueDialog(
              colors: colors,
              icon: 'shield',
              title: l10n.lanUnlockTitle,
              content: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    l10n.lanUnlockSubtitle,
                    style: TextStyle(
                      fontSize: JiyueTokens.fontBase,
                      color: colors.textSecondary,
                      height: 1.45,
                    ),
                  ),
                  const SizedBox(height: 10),
                  JiyueBanner(
                    colors: colors,
                    tone: JiyueBadgeTone.accent,
                    icon: 'qrcode',
                    message: l10n.lanUnlockHost('${uri.host}:${uri.port}'),
                  ),
                  if (errMsg != null) ...[
                    const SizedBox(height: 10),
                    JiyueBanner(
                      colors: colors,
                      tone: JiyueBadgeTone.danger,
                      message: errMsg!,
                    ),
                  ],
                ],
              ),
              actions: [
                JiyueButton(
                  colors: colors,
                  label: l10n.commonCancel,
                  kind: JiyueButtonKind.ghost,
                  size: JiyueControlSize.sm,
                  onPressed: sending ? null : () => Navigator.of(ctx).pop(),
                ),
                const SizedBox(width: 8),
                JiyueButton(
                  colors: colors,
                  label: l10n.lanUnlockConfirmBtn,
                  icon: 'check',
                  kind: JiyueButtonKind.primary,
                  size: JiyueControlSize.sm,
                  loading: sending,
                  onPressed: sending
                      ? null
                      : () async {
                          setDialogState(() {
                            sending = true;
                            errMsg = null;
                          });
                          final client = HttpClient()
                            ..connectionTimeout = const Duration(seconds: 4);
                          try {
                            final req = await client.postUrl(uri);
                            req.headers.set(
                              HttpHeaders.contentTypeHeader,
                              'application/x-www-form-urlencoded',
                            );
                            final token = uri.queryParameters['t'] ?? '';
                            req.write('t=${Uri.encodeQueryComponent(token)}');
                            final resp = await req.close().timeout(
                              const Duration(seconds: 4),
                            );
                            await resp.drain<void>();
                            if (resp.statusCode == 200) {
                              if (ctx.mounted) Navigator.of(ctx).pop();
                              if (context.mounted) {
                                ScaffoldMessenger.of(context).showSnackBar(
                                  SnackBar(content: Text(l10n.lanUnlockSuccess)),
                                );
                              }
                            } else {
                              setDialogState(() {
                                sending = false;
                                errMsg = l10n.lanUnlockFailed(
                                  'HTTP ${resp.statusCode}',
                                );
                              });
                            }
                          } catch (e) {
                            setDialogState(() {
                              sending = false;
                              errMsg = l10n.lanUnlockFailed(e.toString());
                            });
                          } finally {
                            client.close(force: true);
                          }
                        },
                ),
              ],
            );
          },
        );
      },
    );
  }

  static Future<bool> showImportPreviewSheet(
    BuildContext context, {
    required ExportedConfig config,
    required VaultService vaultService,
    required JiyueThemeColors colors,
    bool allowUpdateCurrent = false,
  }) async {
    final l10n = AppLocalizations.of(context);
    final hasSync = config.s3 != null || config.webdav != null;
    final nameCtrl = TextEditingController(text: config.suggestedVaultName);
    var createNewVault = !allowUpdateCurrent;
    var pullNow = hasSync;
    var importing = false;

    final applied = await showModalBottomSheet<bool>(
      context: context,
      backgroundColor: Colors.transparent,
      isScrollControlled: true,
      builder: (ctx) {
        return StatefulBuilder(
          builder: (ctx, setSheetState) {
            return JiyueModalSheet(
              colors: colors,
              icon: 'check',
              title: l10n.vaultActionImportTitle,
              subtitle: hasSync
                  ? l10n.vaultActionImportSubtitleSync
                  : l10n.vaultActionImportSubtitlePlain,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (hasSync) ...[
                    if (allowUpdateCurrent) ...[
                      JiyueSegmented(
                        colors: colors,
                        fullWidth: true,
                        selectedIndex: createNewVault ? 0 : 1,
                        items: [
                          (l10n.vaultActionImportModeNew, 'folder-plus'),
                          (l10n.vaultActionImportModeCurrent, 'settings'),
                        ],
                        onChanged:
                            (i) =>
                                setSheetState(() => createNewVault = i == 0),
                      ),
                      const SizedBox(height: 12),
                    ],
                    if (createNewVault) ...[
                      JiyueTextField(
                        colors: colors,
                        controller: nameCtrl,
                        label: l10n.vaultActionImportNameLabel,
                        hintText: l10n.vaultActionImportNameHint,
                      ),
                      const SizedBox(height: 12),
                    ],
                  ],
                  if (config.s3 != null) ...[
                    JiyueSectionHeader(
                      colors: colors,
                      title: l10n.vaultActionImportS3Header,
                      padding: const EdgeInsets.only(bottom: 6),
                    ),
                    JiyueSectionCard(
                      colors: colors,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            l10n.vaultActionImportBucket(config.s3!.bucket),
                            style: TextStyle(
                              fontSize: JiyueTokens.fontSm,
                              fontWeight: FontWeight.w600,
                              color: colors.textPrimary,
                            ),
                          ),
                          const SizedBox(height: 3),
                          Text(
                            l10n.vaultActionImportEndpoint(config.s3!.endpoint),
                            style: TextStyle(
                              fontSize: JiyueTokens.fontXs,
                              color: colors.textSecondary,
                            ),
                          ),
                          if (config.s3!.rootPrefix.isNotEmpty) ...[
                            const SizedBox(height: 3),
                            Text(
                              l10n.vaultActionImportPrefix(config.s3!.rootPrefix),
                              style: TextStyle(
                                fontSize: JiyueTokens.fontXs,
                                color: colors.textMuted,
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                    const SizedBox(height: 12),
                  ],
                  if (config.webdav != null) ...[
                    JiyueSectionHeader(
                      colors: colors,
                      title: l10n.vaultActionImportDavHeader,
                      padding: const EdgeInsets.only(bottom: 6),
                    ),
                    JiyueSectionCard(
                      colors: colors,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            l10n.vaultActionImportEndpoint(config.webdav!.endpoint),
                            style: TextStyle(
                              fontSize: JiyueTokens.fontSm,
                              fontWeight: FontWeight.w600,
                              color: colors.textPrimary,
                            ),
                          ),
                          if (config.webdav!.root.isNotEmpty) ...[
                            const SizedBox(height: 3),
                            Text(
                              l10n.vaultActionImportDavRoot(config.webdav!.root),
                              style: TextStyle(
                                fontSize: JiyueTokens.fontXs,
                                color: colors.textMuted,
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                    const SizedBox(height: 12),
                  ],
                  if (hasSync) ...[
                    JiyueSectionCard(
                      colors: colors,
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 8,
                      ),
                      child: JiyueSwitchRow(
                        colors: colors,
                        title: l10n.vaultActionImportPullTitle,
                        subtitle: l10n.vaultActionImportPullSubtitle,
                        value: pullNow,
                        onChanged: (v) => setSheetState(() => pullNow = v),
                      ),
                    ),
                    const SizedBox(height: 12),
                  ],
                  if (config.ai != null) ...[
                    JiyueSectionHeader(
                      colors: colors,
                      title: l10n.vaultActionImportAiHeader(
                        config.ai!.providers.length,
                      ),
                      padding: const EdgeInsets.only(bottom: 6),
                    ),
                    JiyueSectionCard(
                      colors: colors,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children:
                            config.ai!.providers.map((p) {
                              return Padding(
                                padding: const EdgeInsets.only(bottom: 4),
                                child: Text(
                                  '${p.name} (${p.chatModel})',
                                  style: TextStyle(
                                    fontSize: JiyueTokens.fontSm,
                                    color: colors.textPrimary,
                                  ),
                                ),
                              );
                            }).toList(),
                      ),
                    ),
                    const SizedBox(height: 12),
                  ],
                  if (config.memos != null) ...[
                    JiyueSectionHeader(
                      colors: colors,
                      title: l10n.vaultActionImportMemosHeader,
                      padding: const EdgeInsets.only(bottom: 6),
                    ),
                    JiyueSectionCard(
                      colors: colors,
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            l10n.vaultActionImportMemosEndpoint(
                              config.memos!.endpoint,
                            ),
                            style: TextStyle(
                              fontSize: JiyueTokens.fontSm,
                              color: colors.textPrimary,
                            ),
                          ),
                          if (config.memos!.token.isNotEmpty) ...[
                            const SizedBox(height: 3),
                            Text(
                              l10n.vaultActionImportMemosToken,
                              style: TextStyle(
                                fontSize: JiyueTokens.fontXs,
                                color: colors.textMuted,
                              ),
                            ),
                          ],
                        ],
                      ),
                    ),
                    const SizedBox(height: 14),
                  ],
                  Row(
                    children: [
                      Expanded(
                        child: JiyueButton(
                          colors: colors,
                          label: l10n.commonCancel,
                          kind: JiyueButtonKind.secondary,
                          expand: true,
                          onPressed:
                              importing ? null : () => Navigator.of(ctx).pop(false),
                        ),
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: JiyueButton(
                          colors: colors,
                          label: importing
                              ? l10n.vaultActionImporting
                              : l10n.vaultActionImportConfirm,
                          icon: 'check',
                          loading: importing,
                          kind: JiyueButtonKind.primary,
                          expand: true,
                          onPressed:
                              importing
                                  ? null
                                  : () async {
                                    setSheetState(() => importing = true);
                                    if (config.ai != null) {
                                      await vaultService.saveAiConfig(
                                        config.ai!,
                                      );
                                    }
                                    if (config.memos != null) {
                                      await vaultService.saveMemosConfig(
                                        config.memos!,
                                      );
                                    }
                                    if (hasSync) {
                                      if (createNewVault) {
                                        await vaultService.importCloudVault(
                                          name: nameCtrl.text.trim(),
                                          s3: config.s3,
                                          webdav: config.webdav,
                                        );
                                      } else if (config.s3 != null) {
                                        await vaultService.saveS3Config(
                                          config.s3!,
                                        );
                                      } else if (config.webdav != null) {
                                        await vaultService.saveWebDavConfig(
                                          config.webdav!,
                                        );
                                      }
                                    }

                                    String syncFeedback =
                                        l10n.vaultActionImportDone;
                                    if (hasSync && pullNow) {
                                      final report =
                                          await vaultService.executeSync();
                                      syncFeedback = report.success
                                          ? report.message
                                          : l10n.vaultActionImportSyncFailed(
                                              report.message,
                                            );
                                    }

                                    if (ctx.mounted) {
                                      Navigator.of(ctx).pop(true);
                                    }
                                    if (context.mounted) {
                                      ScaffoldMessenger.of(context)
                                          .showSnackBar(
                                            SnackBar(
                                              content: Text(syncFeedback),
                                            ),
                                          );
                                    }
                                  },
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            );
          },
        );
      },
    );

    return applied == true;
  }

  /// Displays a clean switcher & manager modal for all local/synced vaults.
  static Future<void> showVaultSwitcherSheet(
    BuildContext context, {
    required VaultService vaultService,
    required JiyueThemeColors colors,
  }) {
    return VaultSwitcherSheet.show(
      context,
      vaultService: vaultService,
      colors: colors,
    );
  }
}
