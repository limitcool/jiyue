import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_markdown/flutter_markdown.dart';
import 'package:url_launcher/url_launcher.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../models/note.dart';
import '../services/enc_block_helper.dart';
import '../services/platform_bridge.dart';
import '../theme/jiyue_theme.dart';
import '../theme/theme_provider.dart';
import '../widgets/ai_polish_sheet.dart';
import '../widgets/enc_block_sheets.dart';
import '../widgets/jiyue_controls.dart';
import '../widgets/jiyue_icon.dart';
import 'editor_page.dart';
import 'graph_page.dart';

class _OutlineHeading {
  final int level;
  final String text;
  final int lineIndex;

  const _OutlineHeading({
    required this.level,
    required this.text,
    required this.lineIndex,
  });
}

class ReaderPage extends StatefulWidget {
  final String notePath;
  final ThemeProvider themeProvider;
  final VaultService vaultService;

  const ReaderPage({
    super.key,
    required this.notePath,
    required this.themeProvider,
    required this.vaultService,
  });

  @override
  State<ReaderPage> createState() => _ReaderPageState();
}

class _ReaderPageState extends State<ReaderPage> with WidgetsBindingObserver {
  final ScrollController _scrollController = ScrollController();

  late String _currentPath;
  NoteDetail? _note;
  bool _loading = true;
  bool _isBookmarked = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _currentPath = widget.notePath;
    _loadNote();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _scrollController.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      _loadNote();
    }
  }

  Future<void> _loadNote() async {
    widget.vaultService.reloadFromDisk();
    final note = await widget.vaultService.getNote(_currentPath);
    if (mounted) {
      setState(() {
        _note = note;
        _isBookmarked =
            note != null && widget.vaultService.isBookmarked(note.path);
        _loading = false;
      });
    }
  }

  /// Converts Obsidian-style image embeds `![[path|alt]]` outside fenced/inline code
  /// into standard Markdown image syntax with a `jiyue-embed:` scheme so `imageBuilder`
  /// can resolve vault-relative paths cleanly.
  String _preprocessMarkdownEmbeds(String raw) {
    final lines = raw.split('\n');
    final out = StringBuffer();
    var inFence = false;
    final embedRe = RegExp(r'!\[\[([^\]|]+)(?:\|([^\]]+))?\]\]');
    for (var i = 0; i < lines.length; i++) {
      final line = lines[i];
      final trimmed = line.trimLeft();
      if (trimmed.startsWith('```') || trimmed.startsWith('~~~')) {
        inFence = !inFence;
        out.write(line);
      } else if (inFence) {
        out.write(line);
      } else {
        // Leave inline code spans untouched by splitting on backticks.
        final parts = line.split('`');
        for (var p = 0; p < parts.length; p++) {
          if (p.isEven) {
            out.write(parts[p].replaceAllMapped(embedRe, (m) {
              final target = (m.group(1) ?? '').trim();
              final alt = (m.group(2) ?? target).trim();
              final encoded = Uri.encodeComponent(target);
              return '![$alt](jiyue-embed:$encoded)';
            }));
          } else {
            out.write('`${parts[p]}`');
          }
        }
      }
      if (i + 1 < lines.length) out.write('\n');
    }
    return out.toString();
  }

  File? _resolveLocalImageFile(String rawRef) {
    final vaultPath = widget.vaultService.vaultPath;
    if (vaultPath.isEmpty) return null;
    final clean = rawRef.replaceAll('\\', '/').trim();
    if (clean.isEmpty) return null;

    final sep = Platform.pathSeparator;
    final noteRel = (_note?.path ?? _currentPath).replaceAll('\\', '/');
    final slash = noteRel.lastIndexOf('/');
    final noteDir = slash > 0 ? noteRel.substring(0, slash) : '';

    final candidates = <String>[
      if (noteDir.isNotEmpty) '$noteDir/$clean',
      clean,
      'attachments/$clean',
      '附件/$clean',
    ];
    for (final rel in candidates) {
      final norm = rel.split('/').where((s) => s.isNotEmpty && s != '.').join(sep);
      if (norm.contains('..')) continue;
      final file = File('$vaultPath$sep$norm');
      if (file.existsSync()) return file;
    }
    // Fall back to matching basename anywhere inside the vault.
    final baseName = clean.split('/').last.toLowerCase();
    try {
      final dir = Directory(vaultPath);
      if (dir.existsSync()) {
        for (final entity in dir.listSync(recursive: true, followLinks: false)) {
          if (entity is File) {
            final name = entity.path.split(sep).last.toLowerCase();
            if (name == baseName) return entity;
          }
        }
      }
    } catch (_) {}
    return null;
  }

  Widget _buildImageMissing(JiyueThemeColors colors, String label) {
    final l10n = AppLocalizations.of(context);
    return Container(
      margin: const EdgeInsets.symmetric(vertical: 6),
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      decoration: BoxDecoration(
        color: colors.elevated,
        borderRadius: BorderRadius.circular(JiyueTokens.radiusSm),
        border: Border.all(color: colors.borderSubtle, width: 1),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          JiyueIcon('photo', color: colors.textMuted, size: 15),
          const SizedBox(width: 6),
          Flexible(
            child: Text(
              l10n.readerImageMissing(label),
              style: TextStyle(
                fontSize: JiyueTokens.fontSm,
                color: colors.textMuted,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildMarkdownImage(
    JiyueThemeColors colors,
    Uri uri,
    String? title,
    String? alt,
  ) {
    final scheme = uri.scheme.toLowerCase();
    if (scheme == 'http' || scheme == 'https') {
      return ClipRRect(
        borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
        child: Image.network(
          uri.toString(),
          errorBuilder: (_, _, _) =>
              _buildImageMissing(colors, alt ?? uri.toString()),
        ),
      );
    }
    String rawRef;
    if (scheme == 'jiyue-embed') {
      rawRef = Uri.decodeComponent(uri.path);
    } else if (scheme == 'file') {
      final f = File.fromUri(uri);
      if (f.existsSync()) {
        return ClipRRect(
          borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
          child: Image.file(
            f,
            errorBuilder: (_, _, _) =>
                _buildImageMissing(colors, alt ?? f.path),
          ),
        );
      }
      return _buildImageMissing(colors, alt ?? uri.toString());
    } else {
      rawRef = Uri.decodeComponent(uri.toString());
    }
    final resolved = _resolveLocalImageFile(rawRef);
    if (resolved != null) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 6),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
          child: Image.file(
            resolved,
            errorBuilder: (_, _, _) => _buildImageMissing(colors, rawRef),
          ),
        ),
      );
    }
    return _buildImageMissing(colors, rawRef);
  }

  String _breadcrumbText() {
    final vault = widget.vaultService.vaultName;
    final clean = (_note?.path ?? _currentPath).replaceAll('\\', '/');
    final slash = clean.lastIndexOf('/');
    if (slash <= 0) return vault;
    final folder = clean.substring(0, slash).split('/').join(' / ');
    return '$vault / $folder';
  }

  List<_OutlineHeading> _extractHeadings(String content) {
    final lines = content.split('\n');
    final headings = <_OutlineHeading>[];
    var inFence = false;

    for (var i = 0; i < lines.length; i++) {
      final trimmed = lines[i].trimLeft();
      if (trimmed.startsWith('```') || trimmed.startsWith('~~~')) {
        inFence = !inFence;
        continue;
      }
      if (inFence) continue;
      final match = RegExp(r'^(#{1,6})\s+(.+?)\s*#*\s*$').firstMatch(trimmed);
      if (match != null) {
        headings.add(
          _OutlineHeading(
            level: match.group(1)!.length,
            text: match.group(2)!.trim(),
            lineIndex: i,
          ),
        );
      }
    }
    return headings;
  }

  Future<void> _openEditor() async {
    if (_note == null) return;
    final updated = await Navigator.of(context).push<bool>(
      MaterialPageRoute(
        builder: (_) => EditorPage(
          notePath: _note!.path,
          initialContent: _note!.content,
          initialModifiedMs: _note!.modifiedMs,
          readOnly: _note!.nonUtf8,
          themeProvider: widget.themeProvider,
          vaultService: widget.vaultService,
        ),
      ),
    );
    if (updated == true) {
      _loadNote();
    }
  }

  Future<void> _toggleBookmark() async {
    if (_note == null) return;
    final added = await widget.vaultService.toggleBookmark(_note!.path);
    if (!mounted) return;
    setState(() => _isBookmarked = added);
    showJiyueSnackBar(context, added
              ? AppLocalizations.of(context).readerBookmarkAdded
              : AppLocalizations.of(context).readerBookmarkRemoved);
  }

  Future<void> _openLinkedTarget(String rawTarget) async {
    final trimmed = rawTarget.trim();
    if (trimmed.isEmpty || _note == null) return;

    if (trimmed.startsWith('http://') || trimmed.startsWith('https://')) {
      final uri = Uri.tryParse(trimmed);
      if (uri != null) {
        final launched = await launchUrl(
          uri,
          mode: LaunchMode.externalApplication,
        );
        if (!launched && mounted) {
          showJiyueSnackBar(context, AppLocalizations.of(context).readerOpenUrlFailed);
        }
      }
      return;
    }

    final resolved = await widget.vaultService.resolveLink(_note!.path, trimmed);
    if (!mounted) return;

    if (resolved != null) {
      await Navigator.of(context).push(
        MaterialPageRoute(
          builder: (_) => ReaderPage(
            notePath: resolved,
            themeProvider: widget.themeProvider,
            vaultService: widget.vaultService,
          ),
        ),
      );
      _loadNote();
      return;
    }

    // Target does not exist yet: offer to create it.
    final beforePipe = trimmed.split('|').first;
    final cleanTitle =
        beforePipe.split('#').first.replaceAll(RegExp(r'\.md$', caseSensitive: false), '').trim();
    if (cleanTitle.isEmpty) return;

    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final shouldCreate = await showDialog<bool>(
      context: context,
      builder: (ctx) {
        return JiyueDialog(
          colors: colors,
          icon: 'file-plus',
          title: l10n.readerCreateLinkTitle,
          content: Text(
            l10n.readerCreateLinkContent(cleanTitle),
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
              label: l10n.readerCreateLinkAction,
              icon: 'plus',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop(true),
            ),
          ],
        );
      },
    );

    if (shouldCreate == true && mounted) {
      final created = await widget.vaultService.createNote(
        cleanTitle,
        '# $cleanTitle\n\n',
      );
      if (created != null && mounted) {
        await Navigator.of(context).push(
          MaterialPageRoute(
            builder: (_) => EditorPage(
              notePath: created.path,
              initialContent: '# $cleanTitle\n\n',
              themeProvider: widget.themeProvider,
              vaultService: widget.vaultService,
            ),
          ),
        );
        _loadNote();
      }
    }
  }

  void _openOutlineSheet() {
    if (_note == null) return;
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final content = _note!.content;
    final totalLines = content.split('\n').length.clamp(1, 1000000);
    final headings = _extractHeadings(content);

    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (ctx) {
        return JiyueModalSheet(
          colors: colors,
          icon: 'hierarchy-2',
          title: l10n.readerOutlineTitle,
          subtitle: l10n.readerOutlineSubtitle(headings.length),
          child: headings.isEmpty
              ? JiyueEmptyState(
                  colors: colors,
                  icon: 'hierarchy-2',
                  title: l10n.readerOutlineEmptyTitle,
                  subtitle: l10n.readerOutlineEmptySubtitle,
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: headings.map((h) {
                    return Padding(
                      padding: EdgeInsets.only(
                        left: ((h.level - 1) * 14).toDouble(),
                        bottom: 6,
                      ),
                      child: JiyueSectionCard(
                        colors: colors,
                        padding: const EdgeInsets.symmetric(
                          horizontal: 12,
                          vertical: 9,
                        ),
                        onTap: () {
                          Navigator.of(ctx).pop();
                          if (_scrollController.hasClients) {
                            final max =
                                _scrollController.position.maxScrollExtent;
                            final ratio =
                                (h.lineIndex / totalLines).clamp(0.0, 1.0);
                            _scrollController.animateTo(
                              max * ratio,
                              duration: const Duration(milliseconds: 260),
                              curve: Curves.easeOutCubic,
                            );
                          }
                        },
                        child: Row(
                          children: [
                            JiyueBadge(
                              colors: colors,
                              label: 'H${h.level}',
                              tone: h.level <= 2
                                  ? JiyueBadgeTone.accent
                                  : JiyueBadgeTone.neutral,
                            ),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                h.text,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  fontSize: JiyueTokens.fontBase,
                                  fontWeight: h.level == 1
                                      ? FontWeight.w600
                                      : FontWeight.w500,
                                  color: colors.textPrimary,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    );
                  }).toList(),
                ),
        );
      },
    );
  }

  void _openLocalGraph() {
    final current = _note;
    if (current == null) return;
    Navigator.of(context).push(
      MaterialPageRoute(
        builder: (graphCtx) => GraphPage(
          vaultService: widget.vaultService,
          themeProvider: widget.themeProvider,
          initialFocusPath: current.path,
          onOpenNote: (path) {
            Navigator.of(graphCtx).pop();
            if (path.toLowerCase() != current.path.toLowerCase()) {
              _openLinkedTarget(path);
            }
          },
        ),
      ),
    );
  }

  void _openLinksSheet() {
    if (_note == null) return;
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final backlinks = _note!.backlinks;
    final outlinks = _note!.wikilinks;

    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (ctx) {
        return JiyueModalSheet(
          colors: colors,
          icon: 'affiliate',
          title: l10n.readerLinksTitle,
          subtitle: l10n.readerLinksSubtitle(backlinks.length, outlinks.length),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              JiyueButton(
                colors: colors,
                label: l10n.readerOpenLocalGraph,
                icon: 'affiliate',
                kind: JiyueButtonKind.secondary,
                size: JiyueControlSize.md,
                expand: true,
                onPressed: () {
                  Navigator.of(ctx).pop();
                  _openLocalGraph();
                },
              ),
              const SizedBox(height: 12),
              JiyueSectionHeader(
                colors: colors,
                title: l10n.readerBacklinksHeader,
              ),
              if (backlinks.isEmpty)
                JiyueBanner(
                  colors: colors,
                  tone: JiyueBadgeTone.neutral,
                  message: l10n.readerBacklinksEmpty,
                )
              else
                ...backlinks.map((item) {
                  return JiyueSectionCard(
                    colors: colors,
                    margin: const EdgeInsets.only(bottom: 8),
                    padding: const EdgeInsets.symmetric(
                      horizontal: 12,
                      vertical: 10,
                    ),
                    onTap: () {
                      Navigator.of(ctx).pop();
                      _openLinkedTarget(item.path);
                    },
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            JiyueIcon('file-text', color: colors.accent, size: 14),
                            const SizedBox(width: 6),
                            Expanded(
                              child: Text(
                                item.title,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  fontSize: JiyueTokens.fontBase,
                                  fontWeight: FontWeight.w600,
                                  color: colors.textPrimary,
                                ),
                              ),
                            ),
                            Text(
                              item.path,
                              style: TextStyle(
                                fontSize: JiyueTokens.fontXs,
                                color: colors.textMuted,
                              ),
                            ),
                          ],
                        ),
                        if (item.snippet.isNotEmpty) ...[
                          const SizedBox(height: 4),
                          Text(
                            item.snippet,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              fontSize: JiyueTokens.fontXs,
                              color: colors.textSecondary,
                              height: 1.4,
                            ),
                          ),
                        ],
                      ],
                    ),
                  );
                }),

              const SizedBox(height: 14),
              JiyueSectionHeader(
                colors: colors,
                title: l10n.readerOutlinksHeader,
              ),
              if (outlinks.isEmpty)
                JiyueBanner(
                  colors: colors,
                  tone: JiyueBadgeTone.neutral,
                  message: l10n.readerOutlinksEmpty,
                )
              else
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: outlinks.map((target) {
                    return JiyueTagChip(
                      colors: colors,
                      icon: 'link',
                      accent: true,
                      label: '[[$target]]',
                      onTap: () {
                        Navigator.of(ctx).pop();
                        _openLinkedTarget(target);
                      },
                    );
                  }).toList(),
                ),
            ],
          ),
        );
      },
    );
  }

  String _formatModifiedTime(AppLocalizations l10n, int ms) {
    if (ms <= 0) return l10n.commonUnknown;
    final dt = DateTime.fromMillisecondsSinceEpoch(ms);
    String two(int n) => n.toString().padLeft(2, '0');
    return '${dt.year}-${two(dt.month)}-${two(dt.day)} ${two(dt.hour)}:${two(dt.minute)}';
  }

  Future<void> _openMoreActionsSheet() async {
    if (_note == null) return;
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final note = _note!;
    final content = note.content;
    final totalChars = content.length;
    final nonSpaceChars = content.replaceAll(RegExp(r'\s+'), '').length;
    final lineCount = content.isEmpty ? 0 : content.split('\n').length;
    final readMinutes = (nonSpaceChars / 350).ceil().clamp(1, 999);

    await showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (ctx) {
        return JiyueModalSheet(
          colors: colors,
          icon: 'dots',
          title: l10n.readerMoreTitle,
          subtitle: note.path,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              JiyueSectionHeader(
                colors: colors,
                title: l10n.readerStatsHeader,
                padding: const EdgeInsets.only(bottom: 6),
              ),
              JiyueSectionCard(
                colors: colors,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _statRow(
                      colors,
                      l10n.readerStatCharsLabel,
                      l10n.readerStatCharsValue(totalChars, nonSpaceChars),
                    ),
                    const SizedBox(height: 6),
                    _statRow(
                      colors,
                      l10n.readerStatLinesLabel,
                      l10n.readerStatLinesValue(lineCount, readMinutes),
                    ),
                    const SizedBox(height: 6),
                    _statRow(
                      colors,
                      l10n.readerStatLinksLabel,
                      l10n.readerStatLinksValue(
                        note.wikilinks.length,
                        note.backlinks.length,
                      ),
                    ),
                    const SizedBox(height: 6),
                    _statRow(
                      colors,
                      l10n.readerStatModifiedLabel,
                      _formatModifiedTime(l10n, note.modifiedMs),
                    ),
                    const SizedBox(height: 6),
                    _statRow(colors, l10n.readerStatPathLabel, note.path),
                  ],
                ),
              ),

              const SizedBox(height: 14),
              JiyueSectionHeader(
                colors: colors,
                title: l10n.readerDocActionsHeader,
                padding: const EdgeInsets.only(bottom: 8),
              ),
              JiyueButton(
                colors: colors,
                label: l10n.readerOpenLocalGraph,
                icon: 'affiliate',
                kind: JiyueButtonKind.secondary,
                size: JiyueControlSize.md,
                expand: true,
                onPressed: () {
                  Navigator.of(ctx).pop();
                  _openLocalGraph();
                },
              ),
              const SizedBox(height: 10),
              Row(
                children: [
                  Expanded(
                    child: JiyueButton(
                      colors: colors,
                      label: l10n.readerCopyAll,
                      icon: 'copy',
                      kind: JiyueButtonKind.secondary,
                      size: JiyueControlSize.md,
                      expand: true,
                      onPressed: () {
                        Clipboard.setData(ClipboardData(text: content));
                        Navigator.of(ctx).pop();
                        showJiyueSnackBar(context, l10n.readerCopyAllDone);
                      },
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: JiyueButton(
                      colors: colors,
                      label: l10n.readerExportShare,
                      icon: 'download',
                      kind: JiyueButtonKind.secondary,
                      size: JiyueControlSize.md,
                      expand: true,
                      onPressed: () async {
                        Navigator.of(ctx).pop();
                        final sep = Platform.pathSeparator;
                        final fullPath =
                            '${widget.vaultService.vaultPath}$sep${note.path.split('/').join(sep)}';
                        final shared = await PlatformBridge.shareFile(
                          fullPath,
                          title: '${note.title}.md',
                        );
                        if (!shared && mounted) {
                          Clipboard.setData(ClipboardData(text: fullPath));
                          showJiyueSnackBar(context, l10n.readerShareFallback);
                        }
                      },
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 10),
              Row(
                children: [
                  Expanded(
                    child: JiyueButton(
                      colors: colors,
                      label: l10n.commonRename,
                      icon: 'pencil',
                      kind: JiyueButtonKind.secondary,
                      size: JiyueControlSize.md,
                      expand: true,
                      onPressed: () {
                        Navigator.of(ctx).pop();
                        _renameCurrentNote();
                      },
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: JiyueButton(
                      colors: colors,
                      label: l10n.readerDeleteNote,
                      icon: 'trash',
                      kind: JiyueButtonKind.danger,
                      size: JiyueControlSize.md,
                      expand: true,
                      onPressed: () {
                        Navigator.of(ctx).pop();
                        _confirmDeleteCurrentNote();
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
  }

  Widget _statRow(JiyueThemeColors colors, String label, String value) {
    return Row(
      children: [
        Text(
          label,
          style: TextStyle(
            fontSize: JiyueTokens.fontXs,
            color: colors.textMuted,
          ),
        ),
        const SizedBox(width: 12),
        Expanded(
          child: Text(
            value,
            textAlign: TextAlign.right,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(
              fontSize: JiyueTokens.fontSm,
              fontWeight: FontWeight.w500,
              color: colors.textPrimary,
            ),
          ),
        ),
      ],
    );
  }

  Future<void> _renameCurrentNote() async {
    if (_note == null) return;
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final ctrl = TextEditingController(text: _note!.title);

    final newTitle = await showDialog<String>(
      context: context,
      builder: (ctx) {
        return JiyueDialog(
          colors: colors,
          icon: 'pencil',
          title: l10n.readerRenameTitle,
          content: JiyueTextField(
            colors: colors,
            controller: ctrl,
            autofocus: true,
            label: l10n.readerRenameLabel,
            hintText: l10n.readerRenameHint,
            onSubmitted: (v) => Navigator.of(ctx).pop(v.trim()),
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
              label: l10n.commonSave,
              icon: 'check',
              kind: JiyueButtonKind.primary,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            ),
          ],
        );
      },
    );

    if (newTitle == null || newTitle.isEmpty || newTitle == _note!.title) {
      return;
    }

    final renamedPath = await widget.vaultService.renameNote(
      _note!.path,
      newTitle,
    );
    if (!mounted) return;
    if (renamedPath != null) {
      _currentPath = renamedPath;
      await _loadNote();
      if (mounted) {
        showJiyueSnackBar(context, l10n.readerRenameDone(newTitle));
      }
    } else {
      showJiyueSnackBar(context, l10n.readerRenameFailed);
    }
  }

  Future<void> _confirmDeleteCurrentNote() async {
    if (_note == null) return;
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) {
        return JiyueDialog(
          colors: colors,
          icon: 'trash',
          title: l10n.readerDeleteNote,
          content: Text(
            l10n.readerDeleteConfirm(_note!.title),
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
              label: l10n.readerDeleteAction,
              icon: 'trash',
              kind: JiyueButtonKind.danger,
              size: JiyueControlSize.sm,
              onPressed: () => Navigator.of(ctx).pop(true),
            ),
          ],
        );
      },
    );

    if (confirmed == true && mounted) {
      final ok = await widget.vaultService.deleteNote(_note!.path);
      if (mounted) {
        if (ok) {
          Navigator.of(context).pop(true);
        } else {
          showJiyueSnackBar(context, l10n.readerDeleteFailed);
        }
      }
    }
  }

  void _openAiPolish() {
    final l10n = AppLocalizations.of(context);
    if (_note == null || _note!.content.trim().isEmpty) {
      showJiyueSnackBar(context, l10n.readerAiEmpty);
      return;
    }
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) => AiPolishSheet(
        initialText: _note!.content,
        vaultService: widget.vaultService,
        themeProvider: widget.themeProvider,
        onApply: (polished, isReplace) async {
          final newContent =
              isReplace ? polished : '${_note!.content}\n\n$polished';
          final ok = await widget.vaultService.saveNote(_note!.path, newContent);
          if (mounted) {
            if (ok) {
              _loadNote();
              showJiyueSnackBar(context, isReplace ? l10n.readerAiReplaced : l10n.readerAiInserted);
            } else {
              showJiyueSnackBar(context, l10n.readerAiSaveFailed);
            }
          }
        },
      ),
    );
  }

  Future<void> _openEncryptedBlock(
    JiyueThemeColors colors,
    EncBlockSpan span,
  ) async {
    final note = _note;
    if (note == null) return;
    await EncBlockSheets.showUnlockAndView(
      context: context,
      colors: colors,
      vaultService: widget.vaultService,
      span: span,
      readOnly: note.nonUtf8,
      onReplaceBlock: (replacement) async {
        final updated = EncBlockHelper.replaceSpan(
          note.content,
          span,
          replacement,
        );
        final ok = await widget.vaultService.saveNote(note.path, updated);
        if (ok && mounted) {
          await _loadNote();
        }
        return ok;
      },
    );
  }

  Widget _buildMarkdownBlock(
    String markdown,
    JiyueThemeColors colors,
  ) {
    return MarkdownBody(
      data: _preprocessMarkdownEmbeds(markdown),
      selectable: true,
      onTapLink: (_, href, _) {
        if (href != null && href.isNotEmpty) {
          _openLinkedTarget(href);
        }
      },
      checkboxBuilder: (checked) => Padding(
        padding: const EdgeInsets.only(right: 6),
        child: Container(
          width: 16,
          height: 16,
          decoration: BoxDecoration(
            color: checked ? colors.accent : Colors.transparent,
            borderRadius: BorderRadius.circular(JiyueTokens.radiusSm),
            border: Border.all(
              color: checked ? colors.accent : colors.textSecondary,
              width: 1.5,
            ),
          ),
          alignment: Alignment.center,
          child: checked
              ? JiyueIcon('check', color: colors.onAccent, size: 11)
              : null,
        ),
      ),
      sizedImageBuilder: (config) => _buildMarkdownImage(
        colors,
        config.uri,
        config.title,
        config.alt,
      ),
      styleSheet: MarkdownStyleSheet(
        p: TextStyle(
          fontSize: JiyueTokens.fontMd,
          height: 1.65,
          color: colors.textPrimary,
        ),
        h1: TextStyle(
          fontSize: JiyueTokens.fontXl,
          fontWeight: FontWeight.w700,
          color: colors.textPrimary,
        ),
        h2: TextStyle(
          fontSize: JiyueTokens.fontLg,
          fontWeight: FontWeight.w600,
          color: colors.textPrimary,
        ),
        h3: TextStyle(
          fontSize: JiyueTokens.fontMd,
          fontWeight: FontWeight.w600,
          color: colors.textPrimary,
        ),
        code: TextStyle(
          fontSize: JiyueTokens.fontSm,
          fontFamily: 'monospace',
          backgroundColor: colors.elevated,
          color: colors.accent,
        ),
        codeblockDecoration: BoxDecoration(
          color: colors.elevated,
          borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
          border: Border.all(color: colors.borderSubtle, width: 1),
        ),
        blockquoteDecoration: BoxDecoration(
          color: colors.panel,
          borderRadius: BorderRadius.circular(JiyueTokens.radiusSm),
          border: Border(
            left: BorderSide(color: colors.accent, width: 3),
          ),
        ),
        listBullet: TextStyle(color: colors.accent),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.themeProvider.colors;

    if (_loading) {
      return Scaffold(
        backgroundColor: colors.surface,
        body: Center(
          child: JiyueSpinner(colors: colors),
        ),
      );
    }

    if (_note == null) {
      return Scaffold(
        backgroundColor: colors.surface,
        appBar: AppBar(
          backgroundColor: colors.panel,
          surfaceTintColor: Colors.transparent,
          elevation: 0,
          leading: Center(
            child: JiyueIconButton(
              colors: colors,
              icon: 'chevron-left',
              size: 34,
              iconSize: 18,
              onPressed: () => Navigator.of(context).pop(),
            ),
          ),
          bottom: PreferredSize(
            preferredSize: const Size.fromHeight(1),
            child: JiyueDivider(colors: colors),
          ),
        ),
        body: JiyueEmptyState(
          colors: colors,
          icon: 'file-text',
          title: l10n.readerNotFoundTitle,
          subtitle: l10n.readerNotFoundSubtitle(_currentPath),
        ),
      );
    }

    final totalLinks = _note!.wikilinks.length + _note!.backlinks.length;

    return Scaffold(
      backgroundColor: colors.surface,
      appBar: AppBar(
        backgroundColor: colors.panel,
        surfaceTintColor: Colors.transparent,
        scrolledUnderElevation: 0,
        elevation: 0,
        centerTitle: true,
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
            onPressed: () => Navigator.of(context).pop(),
          ),
        ),
        title: JiyueSegmented(
          colors: colors,
          items: [
            (l10n.readerModeRead, 'eye'),
            (l10n.readerModeEdit, 'pencil'),
          ],
          selectedIndex: 0,
          onChanged: (idx) {
            if (idx == 1) _openEditor();
          },
        ),
        actions: [
          JiyueIconButton(
            colors: colors,
            icon: 'sparkles',
            size: 32,
            iconSize: 17,
            tooltip: l10n.readerAiTooltip,
            onPressed: _openAiPolish,
          ),
          JiyueIconButton(
            colors: colors,
            icon: 'palette',
            size: 32,
            iconSize: 17,
            tooltip: l10n.readerThemeTooltip,
            onPressed: () {
              const all = JiyueThemeId.values;
              final cur = all.indexOf(widget.themeProvider.themeId);
              final next = all[(cur + 1) % all.length];
              widget.themeProvider.setTheme(next);
            },
          ),
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: JiyueIconButton(
              colors: colors,
              icon: 'dots',
              size: 32,
              iconSize: 17,
              tooltip: l10n.readerMoreTooltip,
              onPressed: _openMoreActionsSheet,
            ),
          ),
        ],
      ),
      body: SingleChildScrollView(
        controller: _scrollController,
        padding: const EdgeInsets.fromLTRB(18, 16, 18, 28),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // 真实库名与子目录面包屑
            Row(
              children: [
                JiyueIcon('folder', color: colors.textMuted, size: 13),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    _breadcrumbText(),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: JiyueTokens.fontXs,
                      color: colors.textMuted,
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),

            // 大标题
            Text(
              _note!.title,
              style: TextStyle(
                fontSize: JiyueTokens.fontXl,
                fontWeight: FontWeight.w700,
                color: colors.textPrimary,
              ),
            ),
            const SizedBox(height: 6),

            // 元信息
            Row(
              children: [
                JiyueIcon('clock', color: colors.textMuted, size: 12),
                const SizedBox(width: 6),
                Text(
                  l10n.readerMetaLine(
                    _note!.content.length,
                    _note!.wikilinks.length,
                    _note!.backlinks.length,
                  ),
                  style: TextStyle(
                    fontSize: JiyueTokens.fontXs,
                    color: colors.textMuted,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 14),

            // WikiLinks 双链胶囊流（智能解析跳转）
            if (_note!.wikilinks.isNotEmpty) ...[
              Wrap(
                spacing: 6,
                runSpacing: 6,
                children: _note!.wikilinks.map((link) {
                  return JiyueTagChip(
                    colors: colors,
                    icon: 'link',
                    accent: true,
                    label: '[[$link]]',
                    onTap: () => _openLinkedTarget(link),
                  );
                }).toList(),
              ),
              const SizedBox(height: 14),
            ],

            JiyueDivider(colors: colors),
            const SizedBox(height: 14),

            if (_note!.nonUtf8) ...[
              JiyueBanner(
                colors: colors,
                tone: JiyueBadgeTone.warn,
                message: l10n.noteReadOnlyNonUtf8,
              ),
              const SizedBox(height: 12),
            ],

            // Markdown 正文渲染（分段识别 jiyue-enc 加密内容块为安全卡片，不暴露密文）
            ...EncBlockHelper.splitSegments(_note!.content).map((seg) {
              if (seg.isEncrypted) {
                final span = seg.encryptedBlock!;
                return JiyueEncryptedBlockCard(
                  colors: colors,
                  title: l10n.encCardTitle,
                  subtitle: l10n.encCardSubtitle,
                  actionLabel: l10n.encCardUnlockBtn,
                  onUnlock: () => _openEncryptedBlock(colors, span),
                );
              }
              return _buildMarkdownBlock(seg.markdown!, colors);
            }),
          ],
        ),
      ),
      bottomNavigationBar: Container(
        decoration: BoxDecoration(
          color: colors.panel,
          border: Border(
            top: BorderSide(color: colors.borderSubtle, width: 1),
          ),
        ),
        child: SafeArea(
          top: false,
          child: SizedBox(
            height: 48,
            child: Row(
              children: [
                _readingAction(
                  colors: colors,
                  icon: 'hierarchy-2',
                  label: l10n.readerActionOutline,
                  color: colors.textSecondary,
                  onTap: _openOutlineSheet,
                ),
                _readingAction(
                  colors: colors,
                  icon: _isBookmarked ? 'bookmark-filled' : 'bookmark',
                  label: _isBookmarked ? l10n.commonBookmarked : l10n.commonBookmark,
                  color: _isBookmarked ? colors.accent : colors.textSecondary,
                  onTap: _toggleBookmark,
                ),
                _readingAction(
                  colors: colors,
                  icon: 'affiliate',
                  label: totalLinks > 0
                      ? l10n.readerActionLinksCount(totalLinks)
                      : l10n.readerActionLinks,
                  color: colors.textSecondary,
                  onTap: _openLinksSheet,
                ),
                _readingAction(
                  colors: colors,
                  icon: 'pencil',
                  label: l10n.readerModeEdit,
                  color: colors.accent,
                  onTap: _openEditor,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _readingAction({
    required JiyueThemeColors colors,
    required String icon,
    required String label,
    required Color color,
    required VoidCallback onTap,
  }) {
    return Expanded(
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
          splashColor: colors.active,
          highlightColor: colors.hover,
          child: SizedBox(
            height: double.infinity,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                JiyueIcon(icon, color: color, size: 15),
                const SizedBox(width: 5),
                Flexible(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: JiyueTokens.fontSm,
                      fontWeight: FontWeight.w500,
                      color: color,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
