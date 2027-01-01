import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../theme/jiyue_theme.dart';
import '../theme/theme_provider.dart';
import '../widgets/ai_polish_sheet.dart';
import '../widgets/enc_block_sheets.dart';
import '../widgets/jiyue_controls.dart';
import '../widgets/jiyue_icon.dart';

class EditorPage extends StatefulWidget {
  final String notePath;
  final String initialContent;
  final int? initialModifiedMs;
  final bool readOnly;
  final ThemeProvider themeProvider;
  final VaultService vaultService;

  const EditorPage({
    super.key,
    required this.notePath,
    required this.initialContent,
    this.initialModifiedMs,
    this.readOnly = false,
    required this.themeProvider,
    required this.vaultService,
  });

  @override
  State<EditorPage> createState() => _EditorPageState();
}

class _EditorPageState extends State<EditorPage> with WidgetsBindingObserver {
  late TextEditingController _controller;
  late String _baseContent;
  bool _saving = false;
  bool _allowPop = false;
  bool _dirty = false;

  String get _draftKey {
    final vaultId = widget.vaultService.activeVault?.id ?? 'default';
    return 'jiyue_draft_${vaultId}_${widget.notePath}';
  }

  bool get _hasUnsavedChanges =>
      !widget.readOnly && _controller.text != _baseContent;

  void _onTextChanged() {
    final dirty = _hasUnsavedChanges;
    if (dirty != _dirty && mounted) {
      setState(() => _dirty = dirty);
    }
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _baseContent = widget.initialContent;
    _controller = TextEditingController(text: widget.initialContent);
    _controller.addListener(_onTextChanged);
    if (!widget.readOnly) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _checkDraft());
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _controller.removeListener(_onTextChanged);
    _controller.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.inactive ||
        state == AppLifecycleState.detached) {
      _persistDraftIfDirty();
    }
  }

  Future<void> _persistDraftIfDirty() async {
    if (!_hasUnsavedChanges) return;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_draftKey, _controller.text);
  }

  Future<void> _clearDraft() async {
    final prefs = await SharedPreferences.getInstance();
    await prefs.remove(_draftKey);
  }

  Future<void> _checkDraft() async {
    final prefs = await SharedPreferences.getInstance();
    final draft = prefs.getString(_draftKey);
    if (draft == null || draft == _baseContent || !mounted) {
      if (draft != null && draft == _baseContent) {
        await prefs.remove(_draftKey);
      }
      return;
    }
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final restore = await showDialog<bool>(
      context: context,
      builder: (ctx) => JiyueDialog(
        colors: colors,
        icon: 'clock',
        title: l10n.editorDraftFoundTitle,
        content: Text(
          l10n.editorDraftFoundBody,
          style: TextStyle(
            fontSize: JiyueTokens.fontBase,
            color: colors.textSecondary,
            height: 1.45,
          ),
        ),
        actions: [
          JiyueButton(
            colors: colors,
            label: l10n.editorDraftDiscard,
            kind: JiyueButtonKind.secondary,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(ctx).pop(false),
          ),
          const SizedBox(width: 8),
          JiyueButton(
            colors: colors,
            label: l10n.editorDraftRestore,
            kind: JiyueButtonKind.primary,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(ctx).pop(true),
          ),
        ],
      ),
    );
    if (!mounted) return;
    if (restore == true) {
      setState(() {
        _controller.text = draft;
        _controller.selection = TextSelection.collapsed(offset: draft.length);
      });
    } else if (restore == false) {
      await _clearDraft();
    }
  }

  Future<bool> _confirmDiscardOrSave() async {
    if (!_hasUnsavedChanges) return true;
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final choice = await showDialog<String>(
      context: context,
      builder: (ctx) => JiyueDialog(
        colors: colors,
        icon: 'alert-triangle',
        title: l10n.editorUnsavedTitle,
        content: Text(
          l10n.editorUnsavedBody,
          style: TextStyle(
            fontSize: JiyueTokens.fontBase,
            color: colors.textSecondary,
            height: 1.45,
          ),
        ),
        actions: [
          JiyueButton(
            colors: colors,
            label: l10n.editorKeepEditing,
            kind: JiyueButtonKind.secondary,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(ctx).pop('keep'),
          ),
          const SizedBox(width: 6),
          JiyueButton(
            colors: colors,
            label: l10n.editorDiscard,
            kind: JiyueButtonKind.danger,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(ctx).pop('discard'),
          ),
          const SizedBox(width: 6),
          JiyueButton(
            colors: colors,
            label: l10n.editorSaveAndExit,
            kind: JiyueButtonKind.primary,
            size: JiyueControlSize.sm,
            onPressed: () => Navigator.of(ctx).pop('save'),
          ),
        ],
      ),
    );
    if (!mounted) return false;
    if (choice == 'discard') {
      await _clearDraft();
      return true;
    }
    if (choice == 'save') {
      await _save();
      return false;
    }
    return false;
  }

  Future<void> _requestBack() async {
    final canLeave = await _confirmDiscardOrSave();
    if (canLeave && mounted) {
      setState(() => _allowPop = true);
      Navigator.of(context).pop(false);
    }
  }

  Future<void> _save() async {
    if (widget.readOnly) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(AppLocalizations.of(context).noteReadOnlyNonUtf8)),
      );
      return;
    }
    setState(() => _saving = true);

    // Check whether the file changed on disk since this editor session began.
    final latest = await widget.vaultService.getNote(widget.notePath);
    if (!mounted) return;
    if (latest != null && latest.nonUtf8) {
      setState(() => _saving = false);
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(AppLocalizations.of(context).noteReadOnlyNonUtf8)),
      );
      return;
    }
    final changedExternally = latest != null &&
        (latest.content != _baseContent ||
            (widget.initialModifiedMs != null &&
                latest.modifiedMs != widget.initialModifiedMs &&
                latest.content != _baseContent));
    if (changedExternally) {
      setState(() => _saving = false);
      final l10n = AppLocalizations.of(context);
      final colors = widget.themeProvider.colors;
      final choice = await showDialog<String>(
        context: context,
        builder: (ctx) => JiyueDialog(
          colors: colors,
          icon: 'alert-triangle',
          title: l10n.editorExternalConflictTitle,
          content: Text(
            l10n.editorExternalConflictBody,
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
              onPressed: () => Navigator.of(ctx).pop('cancel'),
            ),
            const SizedBox(width: 6),
            JiyueButton(
              colors: colors,
              label: l10n.editorReloadDisk,
              kind: JiyueButtonKind.secondary,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop('reload'),
            ),
            const SizedBox(width: 6),
            JiyueButton(
              colors: colors,
              label: l10n.editorOverwrite,
              kind: JiyueButtonKind.danger,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop('overwrite'),
            ),
          ],
        ),
      );
      if (!mounted) return;
      if (choice == 'reload') {
        await _clearDraft();
        setState(() {
          _baseContent = latest.content;
          _controller.text = latest.content;
          _controller.selection =
              TextSelection.collapsed(offset: latest.content.length);
          _dirty = false;
        });
        return;
      }
      if (choice != 'overwrite') {
        return;
      }
      setState(() => _saving = true);
    }

    final ok = await widget.vaultService.saveNote(
      widget.notePath,
      _controller.text,
    );
    if (mounted) {
      setState(() => _saving = false);
      if (ok) {
        await _clearDraft();
        if (!mounted) return;
        setState(() => _allowPop = true);
        Navigator.of(context).pop(true);
      } else {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(AppLocalizations.of(context).editorSaveFailed)),
        );
      }
    }
  }

  void _insertMarkdown(String prefix, [String suffix = '']) {
    final text = _controller.text;
    final selection = _controller.selection;
    if (selection.start < 0) {
      _controller.text = '$text$prefix$suffix';
      return;
    }
    final selectedText = text.substring(selection.start, selection.end);
    final newText = text.replaceRange(
      selection.start,
      selection.end,
      '$prefix$selectedText$suffix',
    );
    _controller.text = newText;
    _controller.selection = TextSelection.collapsed(
      offset: selection.start + prefix.length + selectedText.length,
    );
  }

  Future<void> _openEncryptBlock() async {
    if (widget.readOnly) return;
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final text = _controller.text;
    final selection = _controller.selection;
    final bool hasSelection =
        selection.isValid &&
        !selection.isCollapsed &&
        selection.start >= 0 &&
        selection.end <= text.length;
    final selectedText =
        hasSelection ? text.substring(selection.start, selection.end) : '';

    final encrypted = await EncBlockSheets.showEncryptDialog(
      context: context,
      colors: colors,
      vaultService: widget.vaultService,
      initialText: selectedText,
    );
    if (encrypted == null || !mounted) return;

    final cur = _controller.text;
    final sel = _controller.selection;
    if (hasSelection &&
        sel.isValid &&
        sel.start >= 0 &&
        sel.end <= cur.length &&
        !sel.isCollapsed) {
      final replaced = cur.replaceRange(sel.start, sel.end, encrypted);
      _controller.text = replaced;
      _controller.selection = TextSelection.collapsed(
        offset: sel.start + encrypted.length,
      );
    } else {
      final offset = sel.isValid && sel.start >= 0 && sel.start <= cur.length
          ? sel.start
          : cur.length;
      final prefix = offset > 0 && cur[offset - 1] != '\n' ? '\n\n' : '';
      final suffix = offset < cur.length && cur[offset] != '\n' ? '\n\n' : '\n';
      final inserted = '$prefix$encrypted$suffix';
      _controller.text = cur.replaceRange(offset, offset, inserted);
      _controller.selection = TextSelection.collapsed(
        offset: offset + inserted.length,
      );
    }
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text(l10n.encCreateSuccess)),
    );
  }

  void _openAiPolish([String? customText]) {
    final text = _controller.text;
    final selection = _controller.selection;
    final bool hasSelection =
        selection.isValid &&
        !selection.isCollapsed &&
        selection.start >= 0 &&
        selection.end <= text.length;
    final targetText =
        customText ??
        (hasSelection ? text.substring(selection.start, selection.end) : text);

    if (targetText.trim().isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(AppLocalizations.of(context).editorAiEmpty)),
      );
      return;
    }

    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) => AiPolishSheet(
        initialText: targetText,
        vaultService: widget.vaultService,
        themeProvider: widget.themeProvider,
        onApply: (polished, isReplace) {
          if (isReplace) {
            if (hasSelection && customText == null) {
              final newText = text.replaceRange(
                selection.start,
                selection.end,
                polished,
              );
              _controller.text = newText;
              _controller.selection = TextSelection.collapsed(
                offset: selection.start + polished.length,
              );
            } else {
              _controller.text = polished;
              _controller.selection = TextSelection.collapsed(
                offset: polished.length,
              );
            }
          } else {
            if (hasSelection && customText == null) {
              final insertOffset = selection.end;
              final newText =
                  '${text.substring(0, insertOffset)}\n\n$polished\n${text.substring(insertOffset)}';
              _controller.text = newText;
              _controller.selection = TextSelection.collapsed(
                offset: insertOffset + polished.length + 3,
              );
            } else {
              final newText = '${_controller.text}\n\n$polished';
              _controller.text = newText;
              _controller.selection = TextSelection.collapsed(
                offset: newText.length,
              );
            }
          }
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;

    return PopScope(
      canPop: _allowPop || !_hasUnsavedChanges,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) {
          _requestBack();
        }
      },
      child: Scaffold(
      backgroundColor: colors.surface,
      appBar: AppBar(
        backgroundColor: colors.panel,
        surfaceTintColor: Colors.transparent,
        scrolledUnderElevation: 0,
        elevation: 0,
        bottom: PreferredSize(
          preferredSize: const Size.fromHeight(1),
          child: JiyueDivider(colors: colors),
        ),
        leading: Center(
          child: JiyueIconButton(
            colors: colors,
            icon: 'chevron-left',
            size: 34,
            iconSize: 18,
            tooltip: l10n.commonBack,
            onPressed: _requestBack,
          ),
        ),
        title: Text(
          widget.notePath,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: TextStyle(
            fontSize: JiyueTokens.fontMd,
            fontWeight: FontWeight.w600,
            color: colors.textPrimary,
          ),
        ),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 12),
            child: Center(
              child: JiyueButton(
                colors: colors,
                label: _saving ? l10n.editorSaving : l10n.editorDone,
                icon: 'check',
                loading: _saving,
                kind: JiyueButtonKind.primary,
                size: JiyueControlSize.xs,
                onPressed: (_saving || widget.readOnly) ? null : _save,
              ),
            ),
          ),
        ],
      ),
      body: Column(
        children: [
          if (widget.readOnly)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 10, 12, 0),
              child: JiyueBanner(
                colors: colors,
                tone: JiyueBadgeTone.warn,
                message: l10n.noteReadOnlyNonUtf8,
              ),
            ),
          // 快捷编辑栏
          Container(
            height: 40,
            padding: const EdgeInsets.symmetric(horizontal: 10),
            decoration: BoxDecoration(
              color: colors.panel,
              border: Border(
                bottom: BorderSide(color: colors.borderSubtle, width: 1),
              ),
            ),
            child: ListView(
              scrollDirection: Axis.horizontal,
              children: [
                _aiToolButton(colors, l10n.editorAiPolish, () => _openAiPolish()),
                _encryptToolButton(
                  colors,
                  l10n.encEditorToolLabel,
                  widget.readOnly ? null : _openEncryptBlock,
                ),
                _toolButton(
                  '[[ ]]',
                  l10n.editorToolWikilink,
                  () => _insertMarkdown('[[', ']]'),
                  colors,
                ),
                _toolButton('#', l10n.editorToolH1, () => _insertMarkdown('# '), colors),
                _toolButton('##', l10n.editorToolH2, () => _insertMarkdown('## '), colors),
                _toolButton(
                  '- [ ]',
                  l10n.editorToolTodo,
                  () => _insertMarkdown('- [ ] '),
                  colors,
                ),
                _toolButton(
                  '**B**',
                  l10n.editorToolBold,
                  () => _insertMarkdown('**', '**'),
                  colors,
                ),
                _toolButton(
                  '`code`',
                  l10n.editorToolCode,
                  () => _insertMarkdown('`', '`'),
                  colors,
                ),
                _toolButton(
                  l10n.editorToolQuote,
                  l10n.editorToolQuoteTooltip,
                  () => _insertMarkdown('> '),
                  colors,
                ),
              ],
            ),
          ),
          // 正文多行输入框
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
              child: TextField(
                controller: _controller,
                readOnly: widget.readOnly,
                maxLines: null,
                expands: true,
                cursorColor: colors.accent,
                keyboardType: TextInputType.multiline,
                contextMenuBuilder: (context, editableTextState) {
                  final List<ContextMenuButtonItem> buttonItems =
                      editableTextState.contextMenuButtonItems;
                  buttonItems.insert(
                    0,
                    ContextMenuButtonItem(
                      label: l10n.editorAiPolish,
                      onPressed: () {
                        editableTextState.hideToolbar();
                        _openAiPolish();
                      },
                    ),
                  );
                  if (!widget.readOnly) {
                    buttonItems.insert(
                      1,
                      ContextMenuButtonItem(
                        label: l10n.encEditorMenuLabel,
                        onPressed: () {
                          editableTextState.hideToolbar();
                          _openEncryptBlock();
                        },
                      ),
                    );
                  }
                  return AdaptiveTextSelectionToolbar.buttonItems(
                    anchors: editableTextState.contextMenuAnchors,
                    buttonItems: buttonItems,
                  );
                },
                style: TextStyle(
                  fontSize: JiyueTokens.fontMd,
                  height: 1.65,
                  color: colors.textPrimary,
                  fontFamily: 'monospace',
                ),
                decoration: InputDecoration(
                  border: InputBorder.none,
                  hintText: l10n.editorBodyHint,
                  hintStyle: TextStyle(
                    fontSize: JiyueTokens.fontBase,
                    color: colors.textMuted,
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
      ),
    );
  }

  Widget _aiToolButton(
    JiyueThemeColors colors,
    String label,
    VoidCallback onTap,
  ) {
    final radius = BorderRadius.circular(JiyueTokens.radiusSm);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 3, vertical: 6),
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: onTap,
          borderRadius: radius,
          splashColor: colors.active,
          highlightColor: colors.hover,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 9),
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: colors.accentSoft,
              border: Border.all(
                color: colors.accent.withAlpha(90),
                width: 1,
              ),
              borderRadius: radius,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                JiyueIcon('sparkles', color: colors.accent, size: 12),
                const SizedBox(width: 4),
                Text(
                  label,
                  style: TextStyle(
                    fontSize: JiyueTokens.fontSm,
                    fontWeight: FontWeight.w600,
                    color: colors.accent,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _encryptToolButton(
    JiyueThemeColors colors,
    String label,
    VoidCallback? onTap,
  ) {
    final radius = BorderRadius.circular(JiyueTokens.radiusSm);
    final fg = onTap == null ? colors.textDisabled : colors.accent;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 3, vertical: 6),
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: onTap,
          borderRadius: radius,
          splashColor: colors.active,
          highlightColor: colors.hover,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 9),
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: colors.elevated,
              border: Border.all(
                color: onTap == null
                    ? colors.borderSubtle
                    : colors.accent.withAlpha(80),
                width: 1,
              ),
              borderRadius: radius,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                JiyueIcon('shield', color: fg, size: 12),
                const SizedBox(width: 4),
                Text(
                  label,
                  style: TextStyle(
                    fontSize: JiyueTokens.fontSm,
                    fontWeight: FontWeight.w500,
                    color: fg,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _toolButton(
    String label,
    String tooltip,
    VoidCallback onTap,
    JiyueThemeColors colors,
  ) {
    final radius = BorderRadius.circular(JiyueTokens.radiusSm);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 3, vertical: 6),
      child: Tooltip(
        message: tooltip,
        child: Material(
          color: Colors.transparent,
          child: InkWell(
            onTap: onTap,
            borderRadius: radius,
            splashColor: colors.active,
            highlightColor: colors.hover,
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 9),
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: colors.elevated,
                borderRadius: radius,
                border: Border.all(color: colors.borderSubtle, width: 1),
              ),
              child: Text(
                label,
                style: TextStyle(
                  fontSize: JiyueTokens.fontSm,
                  fontWeight: FontWeight.w500,
                  color: colors.textPrimary,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
