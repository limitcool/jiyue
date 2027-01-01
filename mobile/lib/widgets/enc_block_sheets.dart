import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../services/enc_block_helper.dart';
import '../theme/jiyue_theme.dart';
import 'jiyue_controls.dart';

/// Shared mobile UI flows for ` ```jiyue-enc ` content-block encryption and decryption.
///
/// Decrypted plaintext lives strictly inside RAM-only ephemeral modal state and is cleared
/// automatically when the sheet closes or when the app transitions into the background.
class EncBlockSheets {
  EncBlockSheets._();

  /// Prompts for passphrase, decrypts [span] via Rust FFI, and opens an ephemeral RAM-only
  /// editor/viewer sheet. Calls [onReplaceBlock] when the user saves re-encrypted content or
  /// permanently decrypts the block back to plaintext.
  static Future<void> showUnlockAndView({
    required BuildContext context,
    required JiyueThemeColors colors,
    required VaultService vaultService,
    required EncBlockSpan span,
    required bool readOnly,
    required Future<bool> Function(String replacement) onReplaceBlock,
  }) async {
    final unlocked = await showDialog<({String plaintext, String passphrase})>(
      context: context,
      barrierDismissible: true,
      builder: (_) => _UnlockPassDialog(
        colors: colors,
        vaultService: vaultService,
        rawBlock: span.rawBlock,
      ),
    );

    if (unlocked == null || !context.mounted) return;

    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) => _DecryptedBlockSheet(
        colors: colors,
        vaultService: vaultService,
        initialPlaintext: unlocked.plaintext,
        passphrase: unlocked.passphrase,
        readOnly: readOnly,
        onReplaceBlock: onReplaceBlock,
      ),
    );
  }

  /// Opens a dialog to encrypt [initialText] (or freshly typed text when empty) into a
  /// ` ```jiyue-enc ` block via Rust FFI. Returns the encrypted fenced block string on success.
  static Future<String?> showEncryptDialog({
    required BuildContext context,
    required JiyueThemeColors colors,
    required VaultService vaultService,
    String initialText = '',
  }) {
    return showDialog<String>(
      context: context,
      barrierDismissible: true,
      builder: (_) => _EncryptBlockDialog(
        colors: colors,
        vaultService: vaultService,
        initialText: initialText,
      ),
    );
  }
}

class _UnlockPassDialog extends StatefulWidget {
  final JiyueThemeColors colors;
  final VaultService vaultService;
  final String rawBlock;

  const _UnlockPassDialog({
    required this.colors,
    required this.vaultService,
    required this.rawBlock,
  });

  @override
  State<_UnlockPassDialog> createState() => _UnlockPassDialogState();
}

class _UnlockPassDialogState extends State<_UnlockPassDialog> {
  final TextEditingController _passCtrl = TextEditingController();
  bool _busy = false;
  String? _error;

  @override
  void dispose() {
    _passCtrl.clear();
    _passCtrl.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final l10n = AppLocalizations.of(context);
    final pass = _passCtrl.text;
    if (pass.trim().isEmpty) {
      setState(() => _error = l10n.encCreatePassEmpty);
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    final res = await widget.vaultService.decryptBlock(widget.rawBlock, pass);
    if (!mounted) return;
    if (res.ok) {
      Navigator.of(context).pop((plaintext: res.data, passphrase: pass));
    } else {
      setState(() {
        _busy = false;
        _error = l10n.encUnlockFailed(res.error);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.colors;
    return JiyueDialog(
      colors: colors,
      icon: 'shield',
      title: l10n.encUnlockTitle,
      content: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          JiyueTextField(
            colors: colors,
            controller: _passCtrl,
            hintText: l10n.encUnlockPassHint,
            obscureText: true,
            autofocus: true,
            onSubmitted: (_) => _busy ? null : _submit(),
          ),
          if (_busy) ...[
            const SizedBox(height: 10),
            Text(
              l10n.encUnlockVerifying,
              style: TextStyle(
                fontSize: JiyueTokens.fontXs,
                color: colors.textMuted,
              ),
            ),
          ],
          if (_error != null) ...[
            const SizedBox(height: 10),
            JiyueBanner(
              colors: colors,
              tone: JiyueBadgeTone.danger,
              message: _error!,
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
          onPressed: _busy ? null : () => Navigator.of(context).pop(),
        ),
        const SizedBox(width: 8),
        JiyueButton(
          colors: colors,
          label: l10n.encCardUnlockBtn,
          icon: 'eye',
          kind: JiyueButtonKind.primary,
          size: JiyueControlSize.sm,
          loading: _busy,
          onPressed: _busy ? null : _submit,
        ),
      ],
    );
  }
}

class _DecryptedBlockSheet extends StatefulWidget {
  final JiyueThemeColors colors;
  final VaultService vaultService;
  final String initialPlaintext;
  final String passphrase;
  final bool readOnly;
  final Future<bool> Function(String replacement) onReplaceBlock;

  const _DecryptedBlockSheet({
    required this.colors,
    required this.vaultService,
    required this.initialPlaintext,
    required this.passphrase,
    required this.readOnly,
    required this.onReplaceBlock,
  });

  @override
  State<_DecryptedBlockSheet> createState() => _DecryptedBlockSheetState();
}

class _DecryptedBlockSheetState extends State<_DecryptedBlockSheet>
    with WidgetsBindingObserver {
  late final TextEditingController _textCtrl;
  bool _saving = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _textCtrl = TextEditingController(text: widget.initialPlaintext);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _textCtrl.clear();
    _textCtrl.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    // Auto-close and wipe decrypted plaintext when leaving the app.
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.inactive ||
        state == AppLifecycleState.hidden) {
      _textCtrl.clear();
      if (mounted && Navigator.of(context).canPop()) {
        Navigator.of(context).pop();
      }
    }
  }

  Future<void> _saveReencrypted() async {
    final l10n = AppLocalizations.of(context);
    setState(() {
      _saving = true;
      _error = null;
    });
    final res = await widget.vaultService.encryptBlock(
      _textCtrl.text,
      widget.passphrase,
    );
    if (!mounted) return;
    if (!res.ok) {
      setState(() {
        _saving = false;
        _error = res.error;
      });
      return;
    }
    final saved = await widget.onReplaceBlock(res.data);
    if (!mounted) return;
    if (saved) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(l10n.encViewSaved)),
      );
      Navigator.of(context).pop();
    } else {
      setState(() {
        _saving = false;
        _error = l10n.editorSaveFailed;
      });
    }
  }

  Future<void> _decryptPermanently() async {
    final l10n = AppLocalizations.of(context);
    setState(() {
      _saving = true;
      _error = null;
    });
    final saved = await widget.onReplaceBlock(_textCtrl.text);
    if (!mounted) return;
    if (saved) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(l10n.encViewDecrypted)),
      );
      Navigator.of(context).pop();
    } else {
      setState(() {
        _saving = false;
        _error = l10n.editorSaveFailed;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.colors;
    return JiyueModalSheet(
      colors: colors,
      icon: 'shield',
      title: l10n.encViewTitle,
      subtitle: l10n.encViewSubtitle,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Container(
            constraints: const BoxConstraints(minHeight: 140, maxHeight: 280),
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
            decoration: BoxDecoration(
              color: colors.surface,
              borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
              border: Border.all(color: colors.border, width: 1),
            ),
            child: TextField(
              controller: _textCtrl,
              readOnly: widget.readOnly,
              maxLines: null,
              keyboardType: TextInputType.multiline,
              cursorColor: colors.accent,
              style: TextStyle(
                fontSize: JiyueTokens.fontMd,
                height: 1.6,
                color: colors.textPrimary,
              ),
              decoration: const InputDecoration(
                border: InputBorder.none,
                isDense: true,
                contentPadding: EdgeInsets.zero,
              ),
            ),
          ),
          if (_error != null) ...[
            const SizedBox(height: 10),
            JiyueBanner(
              colors: colors,
              tone: JiyueBadgeTone.danger,
              message: _error!,
            ),
          ],
          const SizedBox(height: 14),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            alignment: WrapAlignment.end,
            children: [
              JiyueButton(
                colors: colors,
                label: l10n.encViewCopyBtn,
                icon: 'copy',
                kind: JiyueButtonKind.secondary,
                size: JiyueControlSize.sm,
                onPressed: () {
                  Clipboard.setData(ClipboardData(text: _textCtrl.text));
                  ScaffoldMessenger.of(context).showSnackBar(
                    SnackBar(content: Text(l10n.encViewCopied)),
                  );
                },
              ),
              if (!widget.readOnly) ...[
                JiyueButton(
                  colors: colors,
                  label: l10n.encViewDecryptPermBtn,
                  kind: JiyueButtonKind.danger,
                  size: JiyueControlSize.sm,
                  onPressed: _saving ? null : _decryptPermanently,
                ),
                JiyueButton(
                  colors: colors,
                  label: l10n.encViewSaveBtn,
                  icon: 'shield',
                  kind: JiyueButtonKind.primary,
                  size: JiyueControlSize.sm,
                  loading: _saving,
                  onPressed: _saving ? null : _saveReencrypted,
                ),
              ],
            ],
          ),
        ],
      ),
    );
  }
}

class _EncryptBlockDialog extends StatefulWidget {
  final JiyueThemeColors colors;
  final VaultService vaultService;
  final String initialText;

  const _EncryptBlockDialog({
    required this.colors,
    required this.vaultService,
    required this.initialText,
  });

  @override
  State<_EncryptBlockDialog> createState() => _EncryptBlockDialogState();
}

class _EncryptBlockDialogState extends State<_EncryptBlockDialog> {
  late final TextEditingController _contentCtrl;
  final TextEditingController _pass1Ctrl = TextEditingController();
  final TextEditingController _pass2Ctrl = TextEditingController();
  bool _busy = false;
  String? _error;

  bool get _needsContentField => widget.initialText.trim().isEmpty;

  @override
  void initState() {
    super.initState();
    _contentCtrl = TextEditingController(text: widget.initialText);
  }

  @override
  void dispose() {
    _contentCtrl.clear();
    _pass1Ctrl.clear();
    _pass2Ctrl.clear();
    _contentCtrl.dispose();
    _pass1Ctrl.dispose();
    _pass2Ctrl.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    final l10n = AppLocalizations.of(context);
    final plain = _contentCtrl.text;
    final p1 = _pass1Ctrl.text;
    final p2 = _pass2Ctrl.text;
    if (plain.trim().isEmpty) {
      setState(() => _error = l10n.encCreateTextEmpty);
      return;
    }
    if (p1.trim().isEmpty) {
      setState(() => _error = l10n.encCreatePassEmpty);
      return;
    }
    if (p1 != p2) {
      setState(() => _error = l10n.encCreatePassMismatch);
      return;
    }
    setState(() {
      _busy = true;
      _error = null;
    });
    final res = await widget.vaultService.encryptBlock(plain, p1);
    if (!mounted) return;
    if (res.ok) {
      Navigator.of(context).pop(res.data);
    } else {
      setState(() {
        _busy = false;
        _error = res.error;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.colors;
    return JiyueDialog(
      colors: colors,
      icon: 'shield',
      title: l10n.encCreateTitle,
      content: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            JiyueBanner(
              colors: colors,
              tone: JiyueBadgeTone.warn,
              message: l10n.encCreateIrrecoverableWarn,
            ),
            const SizedBox(height: 10),
            if (_needsContentField) ...[
              JiyueTextField(
                colors: colors,
                controller: _contentCtrl,
                label: l10n.encCreateTextLabel,
                hintText: l10n.encCreateTextHint,
                maxLines: 4,
                autofocus: true,
              ),
              const SizedBox(height: 10),
            ],
            JiyueTextField(
              colors: colors,
              controller: _pass1Ctrl,
              hintText: l10n.encCreatePassHint,
              obscureText: true,
              autofocus: !_needsContentField,
            ),
            const SizedBox(height: 10),
            JiyueTextField(
              colors: colors,
              controller: _pass2Ctrl,
              hintText: l10n.encCreateConfirmHint,
              obscureText: true,
              onSubmitted: (_) => _busy ? null : _submit(),
            ),
            if (_error != null) ...[
              const SizedBox(height: 10),
              JiyueBanner(
                colors: colors,
                tone: JiyueBadgeTone.danger,
                message: _error!,
              ),
            ],
          ],
        ),
      ),
      actions: [
        JiyueButton(
          colors: colors,
          label: l10n.commonCancel,
          kind: JiyueButtonKind.ghost,
          size: JiyueControlSize.sm,
          onPressed: _busy ? null : () => Navigator.of(context).pop(),
        ),
        const SizedBox(width: 8),
        JiyueButton(
          colors: colors,
          label: l10n.encCreateBtn,
          icon: 'shield',
          kind: JiyueButtonKind.primary,
          size: JiyueControlSize.sm,
          loading: _busy,
          onPressed: _busy ? null : _submit,
        ),
      ],
    );
  }
}
