import 'package:flutter/material.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../models/note.dart';
import '../theme/jiyue_theme.dart';
import 'jiyue_controls.dart';
import 'jiyue_icon.dart';

enum _ShareTarget { inbox, todo, daily }

class ShareImportSheet extends StatefulWidget {
  final SharedPayload payload;
  final VaultService vaultService;
  final JiyueThemeColors colors;
  final VoidCallback onImported;

  const ShareImportSheet({
    super.key,
    required this.payload,
    required this.vaultService,
    required this.colors,
    required this.onImported,
  });

  static Future<void> show(
    BuildContext context, {
    required SharedPayload payload,
    required VaultService vaultService,
    required JiyueThemeColors colors,
    required VoidCallback onImported,
  }) {
    return showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) => ShareImportSheet(
        payload: payload,
        vaultService: vaultService,
        colors: colors,
        onImported: onImported,
      ),
    );
  }

  @override
  State<ShareImportSheet> createState() => _ShareImportSheetState();
}

class _ShareImportSheetState extends State<ShareImportSheet> {
  late final TextEditingController _textCtrl;
  _ShareTarget _target = _ShareTarget.inbox;
  bool _saving = false;

  bool get _hasFiles => widget.payload.filePaths.isNotEmpty;

  @override
  void initState() {
    super.initState();
    _textCtrl = TextEditingController(text: widget.payload.text);
  }

  @override
  void dispose() {
    _textCtrl.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    if (_saving) return;
    setState(() => _saving = true);

    try {
      final noteText = _textCtrl.text.trim();
      if (_hasFiles) {
        var successCount = 0;
        String? lastError;
        for (var i = 0; i < widget.payload.filePaths.length; i++) {
          final path = widget.payload.filePaths[i];
          final res = await widget.vaultService.importFileToInbox(
            path,
            noteText: i == 0 ? noteText : '',
          );
          if (res.success) {
            successCount++;
          } else {
            lastError = res.message;
          }
        }
        if (mounted) {
          final l10n = AppLocalizations.of(context);
          Navigator.of(context).pop();
          widget.onImported();
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(
                successCount > 0
                    ? l10n.shareSavedFiles(successCount)
                    : (lastError ?? l10n.shareImportFilesFailed),
              ),
            ),
          );
        }
        return;
      }

      if (noteText.isEmpty) {
        if (mounted) Navigator.of(context).pop();
        return;
      }

      switch (_target) {
        case _ShareTarget.inbox:
          await widget.vaultService.appendToInbox(noteText, asTodo: false);
          break;
        case _ShareTarget.todo:
          await widget.vaultService.appendToInbox(noteText, asTodo: true);
          break;
        case _ShareTarget.daily:
          await widget.vaultService.appendToDaily(noteText);
          break;
      }

      if (mounted) {
        final l10n = AppLocalizations.of(context);
        Navigator.of(context).pop();
        widget.onImported();
        final label = switch (_target) {
          _ShareTarget.inbox => l10n.inboxModeStream,
          _ShareTarget.todo => l10n.shareTargetTodo,
          _ShareTarget.daily => l10n.inboxTodayDaily,
        };
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.shareSavedTo(label))),
        );
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.colors;
    return JiyueModalSheet(
      colors: colors,
      icon: _hasFiles ? 'photo' : 'bolt',
      title: _hasFiles ? l10n.shareTitleFiles : l10n.shareTitleText,
      subtitle: _hasFiles
          ? l10n.shareSubtitleFiles(widget.payload.filePaths.length)
          : l10n.shareSubtitleText,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (_hasFiles) ...[
            Container(
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: colors.elevated,
                borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
                border: Border.all(color: colors.borderSubtle, width: 1),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: widget.payload.filePaths.map((p) {
                  final name = p.split(RegExp(r'[/\\]')).last;
                  return Padding(
                    padding: const EdgeInsets.symmetric(vertical: 2),
                    child: Row(
                      children: [
                        JiyueIcon('file-text', color: colors.accent, size: 14),
                        const SizedBox(width: 6),
                        Expanded(
                          child: Text(
                            name,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              fontSize: JiyueTokens.fontSm,
                              color: colors.textPrimary,
                            ),
                          ),
                        ),
                      ],
                    ),
                  );
                }).toList(),
              ),
            ),
            const SizedBox(height: 10),
          ],
          JiyueTextField(
            colors: colors,
            controller: _textCtrl,
            maxLines: 4,
            label: _hasFiles ? l10n.shareLabelFilesNote : l10n.shareLabelText,
            hintText: _hasFiles ? l10n.shareHintFilesNote : l10n.shareHintText,
          ),
          if (!_hasFiles) ...[
            const SizedBox(height: 10),
            Row(
              children: [
                JiyueChoiceChip(
                  colors: colors,
                  label: l10n.inboxModeStream,
                  icon: 'bulb',
                  selected: _target == _ShareTarget.inbox,
                  onTap: () => setState(() => _target = _ShareTarget.inbox),
                ),
                const SizedBox(width: 6),
                JiyueChoiceChip(
                  colors: colors,
                  label: l10n.inboxModeTodo,
                  icon: 'checkbox',
                  selected: _target == _ShareTarget.todo,
                  onTap: () => setState(() => _target = _ShareTarget.todo),
                ),
                const SizedBox(width: 6),
                JiyueChoiceChip(
                  colors: colors,
                  label: l10n.inboxTodayDaily,
                  icon: 'calendar',
                  selected: _target == _ShareTarget.daily,
                  onTap: () => setState(() => _target = _ShareTarget.daily),
                ),
              ],
            ),
          ],
          const SizedBox(height: 14),
          JiyueButton(
            colors: colors,
            label: _hasFiles ? l10n.shareSubmitFiles : l10n.shareSubmitText,
            icon: 'check',
            kind: JiyueButtonKind.primary,
            size: JiyueControlSize.lg,
            loading: _saving,
            expand: true,
            onPressed: _save,
          ),
        ],
      ),
    );
  }
}
