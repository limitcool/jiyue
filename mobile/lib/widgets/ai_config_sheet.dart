import 'package:flutter/material.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../models/exported_config.dart';
import '../services/ai_service.dart';
import '../theme/jiyue_theme.dart';
import 'jiyue_controls.dart';
import 'jiyue_icon.dart';

class AiConfigSheet extends StatefulWidget {
  final VaultService vaultService;
  final JiyueThemeColors colors;

  const AiConfigSheet({
    super.key,
    required this.vaultService,
    required this.colors,
  });

  static Future<void> show(
    BuildContext context, {
    required VaultService vaultService,
    required JiyueThemeColors colors,
  }) {
    return showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) => AiConfigSheet(
        vaultService: vaultService,
        colors: colors,
      ),
    );
  }

  @override
  State<AiConfigSheet> createState() => _AiConfigSheetState();
}

class _AiConfigSheetState extends State<AiConfigSheet> {
  late bool _enabled;
  String? _activeChat;
  late List<ExportedAiProvider> _providers;

  String? _testingProviderId;
  JiyueBadgeTone? _testTone;
  String? _testMessage;

  @override
  void initState() {
    super.initState();
    final cfg = widget.vaultService.aiConfig;
    _enabled = cfg?.enabled ?? true;
    _activeChat = cfg?.activeChat;
    _providers = List.from(cfg?.providers ?? []);
    if (_activeChat == null && _providers.isNotEmpty) {
      _activeChat = _providers.first.id;
    }
  }

  Future<void> _saveConfig() async {
    final updated = ExportedAiConfig(
      enabled: _enabled,
      activeChat: _activeChat,
      providers: _providers,
    );
    await widget.vaultService.saveAiConfig(updated);
    if (mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(AppLocalizations.of(context).aiSaved)),
      );
      Navigator.of(context).pop();
    }
  }

  Future<void> _testProvider(
    ExportedAiProvider p, [
    String? customModel,
  ]) async {
    final l10n = AppLocalizations.of(context);
    setState(() {
      _testingProviderId = p.id;
      _testTone = JiyueBadgeTone.neutral;
      _testMessage = l10n.aiProbing(p.name);
    });

    try {
      final res = await AiService.testConnection(
        provider: p,
        customModel: customModel,
      );
      if (mounted) {
        setState(() {
          _testingProviderId = null;
          _testTone = JiyueBadgeTone.ok;
          _testMessage = l10n.aiProbeOk(
            res['latency_ms'] as int,
            res['model'].toString(),
          );
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _testingProviderId = null;
          _testTone = JiyueBadgeTone.danger;
          _testMessage = l10n.aiProbeFailed(
            e.toString().replaceAll('Exception: ', ''),
          );
        });
      }
    }
  }

  void _openEditDialog([ExportedAiProvider? existing]) {
    final l10n = AppLocalizations.of(context);
    final isNew = existing == null;
    final nameCtrl = TextEditingController(text: existing?.name ?? '');
    final urlCtrl = TextEditingController(text: existing?.baseUrl ?? '');
    final modelCtrl = TextEditingController(text: existing?.chatModel ?? '');
    final keyCtrl = TextEditingController(text: existing?.apiKey ?? '');
    final testModelCtrl = TextEditingController();
    String kind =
        existing?.kind.isNotEmpty == true ? existing!.kind : 'openaicompatible';

    JiyueBadgeTone? dialogTone;
    String? dialogTestResult;
    bool dialogTesting = false;

    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (ctx) {
        return StatefulBuilder(
          builder: (dialogCtx, setDialogState) {
            final colors = widget.colors;
            final bool isAnthropic = kind.toLowerCase() == 'anthropic';

            return JiyueModalSheet(
              colors: colors,
              icon: 'sparkles',
              title: isNew
                  ? l10n.aiDialogAddTitle
                  : l10n.aiDialogEditTitle(existing.name),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  JiyueTextField(
                    colors: colors,
                    controller: nameCtrl,
                    label: l10n.aiFieldNameLabel,
                    hintText: l10n.aiFieldNameHint,
                  ),
                  const SizedBox(height: 12),
                  Text(
                    l10n.aiFieldProtocolLabel,
                    style: TextStyle(
                      fontSize: JiyueTokens.fontSm,
                      fontWeight: FontWeight.w500,
                      color: colors.textSecondary,
                    ),
                  ),
                  const SizedBox(height: 6),
                  JiyueSegmented(
                    colors: colors,
                    fullWidth: true,
                    items: [
                      (l10n.aiProtocolOpenAi, null),
                      (l10n.aiProtocolAnthropic, null),
                    ],
                    selectedIndex: isAnthropic ? 1 : 0,
                    onChanged: (idx) {
                      setDialogState(() {
                        kind = idx == 1 ? 'anthropic' : 'openaicompatible';
                      });
                    },
                  ),
                  const SizedBox(height: 12),
                  JiyueTextField(
                    colors: colors,
                    controller: urlCtrl,
                    label: l10n.aiFieldBaseUrlLabel,
                    hintText: l10n.aiFieldBaseUrlHint,
                  ),
                  const SizedBox(height: 12),
                  JiyueTextField(
                    colors: colors,
                    controller: modelCtrl,
                    label: l10n.aiDefaultModel,
                    hintText: l10n.aiFieldModelHint,
                  ),
                  const SizedBox(height: 12),
                  JiyueTextField(
                    colors: colors,
                    controller: keyCtrl,
                    obscureText: true,
                    label: l10n.aiFieldApiKeyLabel,
                    hintText: l10n.aiFieldApiKeyHint,
                  ),
                  const SizedBox(height: 14),
                  JiyueSectionCard(
                    colors: colors,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            JiyueIcon('bolt', color: colors.accent, size: 14),
                            const SizedBox(width: 6),
                            Text(
                              l10n.aiTestModelHeader,
                              style: TextStyle(
                                fontSize: JiyueTokens.fontSm,
                                fontWeight: FontWeight.w600,
                                color: colors.textPrimary,
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                        JiyueTextField(
                          colors: colors,
                          controller: testModelCtrl,
                          hintText: l10n.aiTestModelHint,
                        ),
                        const SizedBox(height: 10),
                        if (dialogTestResult != null && dialogTone != null) ...[
                          JiyueBanner(
                            colors: colors,
                            tone: dialogTone!,
                            message: dialogTestResult!,
                          ),
                          const SizedBox(height: 8),
                        ],
                        Align(
                          alignment: Alignment.centerRight,
                          child: JiyueButton(
                            colors: colors,
                            label: dialogTesting
                                ? l10n.aiProbingBtn
                                : l10n.commonTestConnection,
                            icon: 'bolt',
                            loading: dialogTesting,
                            kind: JiyueButtonKind.secondary,
                            size: JiyueControlSize.sm,
                            onPressed: dialogTesting
                                ? null
                                : () async {
                                    if (urlCtrl.text.trim().isEmpty) {
                                      setDialogState(() {
                                        dialogTone = JiyueBadgeTone.warn;
                                        dialogTestResult = l10n.aiNeedBaseUrl;
                                      });
                                      return;
                                    }
                                    setDialogState(() {
                                      dialogTesting = true;
                                      dialogTone = JiyueBadgeTone.neutral;
                                      dialogTestResult = l10n.aiDialogTesting;
                                    });

                                    final tempProvider = ExportedAiProvider(
                                      id: existing?.id ??
                                          'temp_${DateTime.now().millisecondsSinceEpoch}',
                                      name: nameCtrl.text.trim(),
                                      kind: kind,
                                      baseUrl: urlCtrl.text.trim(),
                                      chatModel: modelCtrl.text.trim(),
                                      apiKey: keyCtrl.text.trim(),
                                    );

                                    try {
                                      final res =
                                          await AiService.testConnection(
                                        provider: tempProvider,
                                        customModel:
                                            testModelCtrl.text.trim(),
                                      );
                                      setDialogState(() {
                                        dialogTesting = false;
                                        dialogTone = JiyueBadgeTone.ok;
                                        dialogTestResult = l10n.aiDialogTestOk(
                                          res['latency_ms'] as int,
                                          res['model'].toString(),
                                        );
                                      });
                                    } catch (e) {
                                      setDialogState(() {
                                        dialogTesting = false;
                                        dialogTone = JiyueBadgeTone.danger;
                                        dialogTestResult = l10n.aiDialogTestFailed(
                                          e.toString().replaceAll('Exception: ', ''),
                                        );
                                      });
                                    }
                                  },
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 16),
                  Row(
                    children: [
                      Expanded(
                        child: JiyueButton(
                          colors: colors,
                          label: l10n.commonCancel,
                          kind: JiyueButtonKind.secondary,
                          expand: true,
                          onPressed: () => Navigator.of(ctx).pop(),
                        ),
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: JiyueButton(
                          colors: colors,
                          label: l10n.aiSaveProvider,
                          icon: 'check',
                          kind: JiyueButtonKind.primary,
                          expand: true,
                          onPressed: () {
                            final name = nameCtrl.text.trim();
                            final url = urlCtrl.text.trim();
                            final model = modelCtrl.text.trim();
                            final key = keyCtrl.text.trim();
                            if (name.isEmpty ||
                                url.isEmpty ||
                                model.isEmpty) {
                              ScaffoldMessenger.of(ctx).showSnackBar(
                                SnackBar(
                                  content: Text(l10n.aiSaveProviderMissing),
                                ),
                              );
                              return;
                            }

                            final providerId = existing?.id ??
                                'provider_${DateTime.now().millisecondsSinceEpoch}';
                            final newProvider = ExportedAiProvider(
                              id: providerId,
                              name: name,
                              kind: kind,
                              baseUrl: url,
                              chatModel: model,
                              apiKey: key,
                            );

                            setState(() {
                              if (isNew) {
                                _providers.add(newProvider);
                                _activeChat ??= providerId;
                              } else {
                                final idx = _providers
                                    .indexWhere((p) => p.id == existing.id);
                                if (idx >= 0) {
                                  _providers[idx] = newProvider;
                                }
                              }
                            });

                            Navigator.of(ctx).pop();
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
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.colors;

    return JiyueModalSheet(
      colors: colors,
      icon: 'sparkles',
      title: l10n.aiTitle,
      subtitle: l10n.aiSubtitle,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          JiyueSectionCard(
            colors: colors,
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: JiyueSwitchRow(
              colors: colors,
              title: l10n.aiEnableTitle,
              subtitle: l10n.aiEnableSubtitle,
              value: _enabled,
              onChanged: (v) => setState(() => _enabled = v),
            ),
          ),
          const SizedBox(height: 12),
          if (_testMessage != null && _testTone != null) ...[
            JiyueBanner(
              colors: colors,
              tone: _testTone!,
              message: _testMessage!,
            ),
            const SizedBox(height: 12),
          ],
          JiyueSectionHeader(
            colors: colors,
            title: l10n.aiConfiguredHeader(_providers.length),
            trailing: JiyueButton(
              colors: colors,
              label: l10n.aiAddProvider,
              icon: 'plus',
              kind: JiyueButtonKind.ghost,
              size: JiyueControlSize.xs,
              onPressed: () => _openEditDialog(),
            ),
          ),
          if (_providers.isEmpty)
            JiyueSectionCard(
              colors: colors,
              child: JiyueEmptyState(
                colors: colors,
                icon: 'bulb',
                title: l10n.aiEmptyTitle,
                subtitle: l10n.aiEmptySubtitle,
                action: JiyueButton(
                  colors: colors,
                  label: l10n.aiAddProvider,
                  icon: 'plus',
                  kind: JiyueButtonKind.primary,
                  size: JiyueControlSize.sm,
                  onPressed: () => _openEditDialog(),
                ),
              ),
            )
          else
            ..._providers.map((p) {
              final isActive = _activeChat == p.id;
              final isTesting = _testingProviderId == p.id;
              final isAnthropic = p.kind.toLowerCase() == 'anthropic';

              return JiyueSectionCard(
                colors: colors,
                active: isActive,
                margin: const EdgeInsets.only(bottom: 10),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Row(
                            children: [
                              Flexible(
                                child: Text(
                                  p.name,
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                  style: TextStyle(
                                    fontSize: JiyueTokens.fontMd,
                                    fontWeight: FontWeight.w600,
                                    color: colors.textPrimary,
                                  ),
                                ),
                              ),
                              const SizedBox(width: 6),
                              JiyueBadge(
                                colors: colors,
                                label: isAnthropic ? 'Anthropic' : 'OpenAI',
                                tone: isAnthropic
                                    ? JiyueBadgeTone.warn
                                    : JiyueBadgeTone.ok,
                              ),
                              if (isActive) ...[
                                const SizedBox(width: 6),
                                JiyueBadge(
                                  colors: colors,
                                  label: l10n.aiCurrentDefault,
                                  tone: JiyueBadgeTone.accent,
                                ),
                              ],
                            ],
                          ),
                        ),
                        const SizedBox(width: 6),
                        JiyueIconButton(
                          colors: colors,
                          icon: 'pencil',
                          size: 28,
                          iconSize: 14,
                          tooltip: l10n.aiEditTooltip,
                          onPressed: () => _openEditDialog(p),
                        ),
                        const SizedBox(width: 2),
                        JiyueIconButton(
                          colors: colors,
                          icon: 'trash',
                          size: 28,
                          iconSize: 14,
                          danger: true,
                          tooltip: l10n.aiDeleteTooltip,
                          onPressed: () {
                            setState(() {
                              _providers
                                  .removeWhere((item) => item.id == p.id);
                              if (_activeChat == p.id) {
                                _activeChat = _providers.isNotEmpty
                                    ? _providers.first.id
                                    : null;
                              }
                            });
                          },
                        ),
                      ],
                    ),
                    const SizedBox(height: 6),
                    Text(
                      '${p.baseUrl} · ${p.chatModel}',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: JiyueTokens.fontXs,
                        color: colors.textSecondary,
                      ),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      p.apiKey.isNotEmpty ? l10n.aiKeySet : l10n.aiKeyUnset,
                      style: TextStyle(
                        fontSize: JiyueTokens.fontXs,
                        color: p.apiKey.isNotEmpty ? colors.ok : colors.warn,
                      ),
                    ),
                    JiyueDivider(
                      colors: colors,
                      margin: const EdgeInsets.symmetric(vertical: 10),
                    ),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        if (!isActive)
                          JiyueButton(
                            colors: colors,
                            label: l10n.aiSetDefault,
                            kind: JiyueButtonKind.ghost,
                            size: JiyueControlSize.xs,
                            onPressed: () =>
                                setState(() => _activeChat = p.id),
                          )
                        else
                          JiyueBadge(
                            colors: colors,
                            label: l10n.aiDefaultModel,
                            tone: JiyueBadgeTone.accent,
                            icon: 'check',
                          ),
                        JiyueButton(
                          colors: colors,
                          label: isTesting
                              ? l10n.commonTesting
                              : l10n.commonTestConnection,
                          icon: 'bolt',
                          loading: isTesting,
                          kind: JiyueButtonKind.secondary,
                          size: JiyueControlSize.xs,
                          onPressed: isTesting ? null : () => _testProvider(p),
                        ),
                      ],
                    ),
                  ],
                ),
              );
            }),
          const SizedBox(height: 10),
          JiyueButton(
            colors: colors,
            label: l10n.aiSaveApply,
            icon: 'check',
            kind: JiyueButtonKind.primary,
            size: JiyueControlSize.lg,
            expand: true,
            onPressed: _saveConfig,
          ),
        ],
      ),
    );
  }
}
