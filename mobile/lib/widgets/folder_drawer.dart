import 'package:flutter/material.dart';
import '../l10n/app_localizations.dart';
import '../models/note.dart';
import '../models/note_folder.dart';
import '../theme/jiyue_theme.dart';
import 'jiyue_controls.dart';
import 'jiyue_icon.dart';

/// Obsidian-style slide-out drawer showing a collapsible folder & note tree
/// for fast switching on mobile.
class FolderDrawer extends StatefulWidget {
  final String vaultName;
  final List<NoteSummary> notes;
  final String currentFolder;
  final bool groupByFolder;
  final bool isBookmarkedFilter;
  final int bookmarkCount;
  final JiyueThemeColors colors;
  final VoidCallback onSelectAll;
  final VoidCallback onSelectBookmarks;
  final ValueChanged<String> onSelectFolder;
  final ValueChanged<String> onOpenNote;
  final VoidCallback onSwitchVault;
  final VoidCallback onCreateNote;
  final VoidCallback? onOpenGraph;

  const FolderDrawer({
    super.key,
    required this.vaultName,
    required this.notes,
    required this.currentFolder,
    required this.groupByFolder,
    required this.isBookmarkedFilter,
    required this.bookmarkCount,
    required this.colors,
    required this.onSelectAll,
    required this.onSelectBookmarks,
    required this.onSelectFolder,
    required this.onOpenNote,
    required this.onSwitchVault,
    required this.onCreateNote,
    this.onOpenGraph,
  });

  @override
  State<FolderDrawer> createState() => _FolderDrawerState();
}

class _FolderDrawerState extends State<FolderDrawer> {
  final Set<String> _expanded = {};

  @override
  void initState() {
    super.initState();
    _expandAncestors(widget.currentFolder);
  }

  @override
  void didUpdateWidget(covariant FolderDrawer oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.currentFolder != widget.currentFolder) {
      _expandAncestors(widget.currentFolder);
    }
  }

  void _expandAncestors(String folderPath) {
    final segs = folderSegmentsOf(folderPath);
    for (var i = 0; i < segs.length; i++) {
      _expanded.add(segs.sublist(0, i + 1).join('/'));
    }
  }

  void _toggleFolder(String path) {
    setState(() {
      if (!_expanded.remove(path)) {
        _expanded.add(path);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.colors;
    final screenW = MediaQuery.sizeOf(context).width;
    final drawerW = (screenW * 0.82).clamp(260.0, 320.0);
    final rootListing = buildFolderListing(widget.notes, '');
    final allSelected =
        !widget.isBookmarkedFilter && widget.currentFolder.isEmpty;

    return Drawer(
      width: drawerW,
      backgroundColor: colors.panel,
      elevation: 0,
      shape: const RoundedRectangleBorder(borderRadius: BorderRadius.zero),
      child: Container(
        decoration: BoxDecoration(
          border: Border(
            right: BorderSide(color: colors.borderSubtle, width: 1),
          ),
        ),
        child: SafeArea(
          child: Column(
            children: [
              // 顶部标题栏
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 10, 10),
                child: Row(
                  children: [
                    Image.asset(
                      'assets/logo/icon-256.png',
                      width: 22,
                      height: 22,
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            widget.vaultName,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              fontSize: JiyueTokens.fontMd,
                              fontWeight: FontWeight.w600,
                              color: colors.textPrimary,
                            ),
                          ),
                          Text(
                            l10n.drawerNoteCount(widget.notes.length),
                            style: TextStyle(
                              fontSize: JiyueTokens.fontXs,
                              color: colors.textMuted,
                            ),
                          ),
                        ],
                      ),
                    ),
                    JiyueIconButton(
                      colors: colors,
                      icon: 'x',
                      size: 32,
                      iconSize: 16,
                      tooltip: l10n.drawerCloseTooltip,
                      onPressed: () => Navigator.of(context).pop(),
                    ),
                  ],
                ),
              ),
              JiyueDivider(colors: colors),

              // 快捷入口 + 目录树
              Expanded(
                child: ListView(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 8,
                    vertical: 8,
                  ),
                  children: [
                    _quickItem(
                      icon: 'file-text',
                      label: l10n.drawerAllNotes,
                      count: widget.notes.length,
                      selected: allSelected,
                      onTap: () {
                        Navigator.of(context).pop();
                        widget.onSelectAll();
                      },
                    ),
                    if (widget.bookmarkCount > 0)
                      _quickItem(
                        icon: 'bookmark-filled',
                        label: l10n.commonBookmarked,
                        count: widget.bookmarkCount,
                        selected: widget.isBookmarkedFilter,
                        onTap: () {
                          Navigator.of(context).pop();
                          widget.onSelectBookmarks();
                        },
                      ),
                    if (widget.onOpenGraph != null)
                      _quickItem(
                        icon: 'affiliate',
                        label: l10n.drawerGraph,
                        selected: false,
                        onTap: () {
                          Navigator.of(context).pop();
                          widget.onOpenGraph!();
                        },
                      ),
                    Padding(
                      padding: const EdgeInsets.fromLTRB(8, 12, 8, 4),
                      child: Text(
                        l10n.drawerDirectory,
                        style: TextStyle(
                          fontSize: JiyueTokens.fontXs,
                          fontWeight: FontWeight.w600,
                          color: colors.textMuted,
                        ),
                      ),
                    ),
                    if (rootListing.isEmpty)
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 8,
                          vertical: 16,
                        ),
                        child: Text(
                          l10n.drawerEmpty,
                          style: TextStyle(
                            fontSize: JiyueTokens.fontSm,
                            color: colors.textMuted,
                          ),
                        ),
                      )
                    else
                      ..._buildTreeRows(rootListing, 0),
                  ],
                ),
              ),

              // 底部操作栏
              JiyueDivider(colors: colors),
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 10, 12, 10),
                child: Row(
                  children: [
                    Expanded(
                      child: JiyueButton(
                        colors: colors,
                        label: l10n.drawerSwitchVault,
                        icon: 'selector',
                        kind: JiyueButtonKind.secondary,
                        size: JiyueControlSize.sm,
                        onPressed: () {
                          Navigator.of(context).pop();
                          widget.onSwitchVault();
                        },
                      ),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: JiyueButton(
                        colors: colors,
                        label: l10n.vaultNewNote,
                        icon: 'plus',
                        kind: JiyueButtonKind.primary,
                        size: JiyueControlSize.sm,
                        onPressed: () {
                          Navigator.of(context).pop();
                          widget.onCreateNote();
                        },
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _quickItem({
    required String icon,
    required String label,
    int? count,
    required bool selected,
    required VoidCallback onTap,
  }) {
    final colors = widget.colors;
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
        child: Container(
          height: 36,
          padding: const EdgeInsets.symmetric(horizontal: 10),
          decoration: BoxDecoration(
            color: selected ? colors.accentSoft : Colors.transparent,
            borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
          ),
          child: Row(
            children: [
              JiyueIcon(
                icon,
                color: selected ? colors.accent : colors.textSecondary,
                size: 15,
              ),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: JiyueTokens.fontSm,
                    fontWeight: selected ? FontWeight.w600 : FontWeight.w500,
                    color: selected ? colors.accent : colors.textPrimary,
                  ),
                ),
              ),
              if (count != null)
                Text(
                  '$count',
                  style: TextStyle(
                    fontSize: JiyueTokens.fontXs,
                    color: selected ? colors.accent : colors.textMuted,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  List<Widget> _buildTreeRows(FolderListing listing, int depth) {
    final rows = <Widget>[];
    for (final folder in listing.subfolders) {
      final isExpanded = _expanded.contains(folder.path);
      final isSelected =
          widget.groupByFolder &&
          !widget.isBookmarkedFilter &&
          widget.currentFolder == folder.path;
      rows.add(_folderRow(folder, depth, isExpanded, isSelected));
      if (isExpanded) {
        final childListing = buildFolderListing(widget.notes, folder.path);
        rows.addAll(_buildTreeRows(childListing, depth + 1));
      }
    }
    for (final note in listing.directNotes) {
      rows.add(_noteRow(note, depth));
    }
    return rows;
  }

  Widget _folderRow(
    FolderEntry folder,
    int depth,
    bool isExpanded,
    bool isSelected,
  ) {
    final colors = widget.colors;
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: () {
          Navigator.of(context).pop();
          widget.onSelectFolder(folder.path);
        },
        borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
        child: Container(
          height: 36,
          padding: EdgeInsets.only(left: 4.0 + depth * 14.0, right: 10),
          decoration: BoxDecoration(
            color: isSelected ? colors.accentSoft : Colors.transparent,
            borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
          ),
          child: Row(
            children: [
              GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: () => _toggleFolder(folder.path),
                child: Padding(
                  padding: const EdgeInsets.all(6),
                  child: JiyueIcon(
                    isExpanded ? 'chevron-down' : 'chevron-right',
                    color: colors.textMuted,
                    size: 13,
                  ),
                ),
              ),
              JiyueIcon(
                isExpanded ? 'folder-open' : 'folder',
                color: isSelected ? colors.accent : colors.textSecondary,
                size: 15,
              ),
              const SizedBox(width: 7),
              Expanded(
                child: Text(
                  folder.name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: JiyueTokens.fontSm,
                    fontWeight: isSelected ? FontWeight.w600 : FontWeight.w500,
                    color: isSelected ? colors.accent : colors.textPrimary,
                  ),
                ),
              ),
              const SizedBox(width: 6),
              Text(
                '${folder.noteCount}',
                style: TextStyle(
                  fontSize: JiyueTokens.fontXs,
                  color: isSelected ? colors.accent : colors.textMuted,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _noteRow(NoteSummary note, int depth) {
    final colors = widget.colors;
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: () {
          Navigator.of(context).pop();
          widget.onOpenNote(note.path);
        },
        borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
        child: Container(
          height: 34,
          padding: EdgeInsets.only(left: 28.0 + depth * 14.0, right: 10),
          child: Row(
            children: [
              JiyueIcon('file-text', color: colors.textMuted, size: 13),
              const SizedBox(width: 7),
              Expanded(
                child: Text(
                  note.title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: JiyueTokens.fontSm,
                    color: colors.textSecondary,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
