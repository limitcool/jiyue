import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../models/graph_data.dart';
import '../services/graph_layout.dart';
import '../theme/jiyue_theme.dart';
import '../theme/theme_provider.dart';
import '../widgets/jiyue_controls.dart';
import '../widgets/jiyue_icon.dart';

const double _kMinZoom = 0.45;
const double _kMaxZoom = 4.5;
const double _kTouchHitRadius = 24.0;
const int _kAlwaysLabeledCount = 10;

/// Interactive mobile Knowledge Graph page supporting both global and local
/// (`1` / `2` hop) modes, pinch-to-zoom, pan, tag/search filters, isolated-note
/// toggling, and a bottom preview card to jump into a note or local subgraph.
class GraphPage extends StatefulWidget {
  final VaultService vaultService;
  final ThemeProvider themeProvider;
  final String? initialFocusPath;
  final KnowledgeGraphData? initialGraph;
  final ValueChanged<String> onOpenNote;

  const GraphPage({
    super.key,
    required this.vaultService,
    required this.themeProvider,
    this.initialFocusPath,
    this.initialGraph,
    required this.onOpenNote,
  });

  @override
  State<GraphPage> createState() => _GraphPageState();
}

class _GraphPageState extends State<GraphPage> {
  final TextEditingController _searchController = TextEditingController();

  KnowledgeGraphData _fullGraph = const KnowledgeGraphData.empty();
  GraphSubgraph _subgraph = const GraphSubgraph.empty();
  List<GraphPoint> _positions = const [];

  bool _loading = true;
  bool _layoutBusy = false;
  int _layoutSeq = 0;

  String? _focusPath;
  int _localDepth = 1;
  String _query = '';
  String? _tagFilter;
  bool _showIsolated = true;
  bool _filterExpanded = false;

  int? _selectedIndex;
  double _zoom = 1.0;
  Offset _pan = Offset.zero;
  double _gestureBaseZoom = 1.0;
  Offset _gestureBasePan = Offset.zero;
  Offset _gestureBaseFocal = Offset.zero;
  Size _lastCanvasSize = Size.zero;

  @override
  void initState() {
    super.initState();
    _focusPath = widget.initialFocusPath?.replaceAll('\\', '/').trim();
    if (_focusPath != null && _focusPath!.isEmpty) {
      _focusPath = null;
    }
    if (widget.initialGraph != null) {
      _fullGraph = widget.initialGraph!;
      _loading = false;
      _subgraph = filterGraph(
        _fullGraph,
        focusPath: _focusPath,
        localDepth: _localDepth,
        query: _query,
        tagFilter: _tagFilter,
        showIsolated: _showIsolated,
      );
      if (_subgraph.nodes.isNotEmpty && _subgraph.nodes.length <= 40) {
        final edgePairs = <(int, int)>[
          for (final e in _subgraph.edges) (e.from, e.to),
        ];
        _positions = computeForceLayout(
          _subgraph.nodes.length,
          edgePairs,
          focusIndex: _subgraph.focusIndex,
        );
      } else if (_subgraph.nodes.length > 40) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) {
            _recomputeSubgraph(resetView: true);
          }
        });
      }
    } else {
      _loadGraph(fromInit: true);
    }
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  bool get _hasActiveFilters =>
      _query.trim().isNotEmpty || _tagFilter != null || !_showIsolated;

  Future<void> _loadGraph({bool fromInit = false}) async {
    if (fromInit) {
      _loading = true;
    } else {
      setState(() => _loading = true);
    }
    final data = await widget.vaultService.getGraph();
    if (!mounted) return;
    _fullGraph = data;
    setState(() => _loading = false);
    await _recomputeSubgraph(resetView: true);
  }

  Future<void> _recomputeSubgraph({bool resetView = false}) async {
    final prevSelectedPath = _selectedIndex != null &&
            _selectedIndex! < _subgraph.nodes.length
        ? _subgraph.nodes[_selectedIndex!].path
        : null;

    final nextSub = filterGraph(
      _fullGraph,
      focusPath: _focusPath,
      localDepth: _localDepth,
      query: _query,
      tagFilter: _tagFilter,
      showIsolated: _showIsolated,
    );

    final seq = ++_layoutSeq;
    setState(() {
      _subgraph = nextSub;
      _layoutBusy = nextSub.nodes.length > 40;
      if (resetView) {
        _zoom = 1.0;
        _pan = Offset.zero;
      }
      if (prevSelectedPath == null) {
        _selectedIndex = null;
      } else {
        final idx = nextSub.nodes.indexWhere(
          (n) => n.path.toLowerCase() == prevSelectedPath.toLowerCase(),
        );
        _selectedIndex = idx >= 0 ? idx : null;
      }
    });

    if (nextSub.nodes.isEmpty) {
      setState(() {
        _positions = const [];
        _layoutBusy = false;
      });
      return;
    }

    final edgePairs = <(int, int)>[
      for (final e in nextSub.edges) (e.from, e.to),
    ];
    final computed = await computeForceLayoutAsync(
      nextSub.nodes.length,
      edgePairs,
      focusIndex: nextSub.focusIndex,
    );
    if (!mounted || seq != _layoutSeq) return;
    setState(() {
      _positions = computed;
      _layoutBusy = false;
    });
  }

  void _setZoom(double nextZoom, {Offset? focalLocal}) {
    final clamped = nextZoom.clamp(_kMinZoom, _kMaxZoom);
    if (_lastCanvasSize.isEmpty || focalLocal == null) {
      setState(() => _zoom = clamped);
      return;
    }
    final center = Offset(
      _lastCanvasSize.width * 0.5,
      _lastCanvasSize.height * 0.5,
    );
    final oldZoom = _zoom;
    if ((clamped - oldZoom).abs() < 1e-4) return;
    final ratio = clamped / oldZoom;
    final nextPan = (focalLocal - center) * (1 - ratio) + _pan * ratio;
    setState(() {
      _zoom = clamped;
      _pan = nextPan;
    });
  }

  void _resetView() {
    setState(() {
      _zoom = 1.0;
      _pan = Offset.zero;
    });
  }

  Offset _nodeScreenOffset(int index, Size size) {
    final p = _positions[index];
    final pad = 34.0;
    final usableW = math.max(size.width - pad * 2, 1.0);
    final usableH = math.max(size.height - pad * 2, 1.0);
    final base = Offset(pad + p.x * usableW, pad + p.y * usableH);
    final center = Offset(size.width * 0.5, size.height * 0.5);
    return center + (base - center) * _zoom + _pan;
  }

  double _nodeRadius(int index) {
    final deg = index < _subgraph.degrees.length ? _subgraph.degrees[index] : 0;
    final isFocus = _subgraph.focusIndex == index;
    if (deg == 0 && !isFocus) return 4.5;
    final r = 5.5 + math.sqrt(deg.toDouble()) * 2.2;
    return (isFocus ? r + 2.0 : r).clamp(5.5, 13.5);
  }

  void _handleCanvasTap(TapUpDetails details) {
    if (_positions.isEmpty || _lastCanvasSize.isEmpty) {
      if (_selectedIndex != null) {
        setState(() => _selectedIndex = null);
      }
      return;
    }
    final tap = details.localPosition;
    int? hit;
    double bestDist = _kTouchHitRadius;
    for (var i = 0; i < _positions.length; i++) {
      final pos = _nodeScreenOffset(i, _lastCanvasSize);
      final d = (pos - tap).distance;
      final threshold = math.max(_kTouchHitRadius, _nodeRadius(i) + 12.0);
      if (d <= threshold && d < bestDist) {
        bestDist = d;
        hit = i;
      }
    }
    setState(() => _selectedIndex = hit);
  }

  void _enterLocalGraph(String path) {
    setState(() {
      _focusPath = path;
      _selectedIndex = null;
      _localDepth = 1;
    });
    _recomputeSubgraph(resetView: true);
  }

  void _returnToGlobal() {
    setState(() {
      _focusPath = null;
      _selectedIndex = null;
    });
    _recomputeSubgraph(resetView: true);
  }

  String _focusTitle() {
    final focusIdx = _subgraph.focusIndex;
    if (focusIdx != null && focusIdx < _subgraph.nodes.length) {
      return _subgraph.nodes[focusIdx].title;
    }
    final raw = _focusPath ?? '';
    final name = raw.split('/').last;
    return name.endsWith('.md') ? name.substring(0, name.length - 3) : name;
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    return ListenableBuilder(
      listenable: widget.themeProvider,
      builder: (context, _) {
        final colors = widget.themeProvider.colors;
        final isLocal = _focusPath != null;

        return Scaffold(
      backgroundColor: colors.canvas,
      appBar: AppBar(
        backgroundColor: colors.panel,
        surfaceTintColor: Colors.transparent,
        scrolledUnderElevation: 0,
        elevation: 0,
        leadingWidth: 46,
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
        titleSpacing: 4,
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              isLocal ? l10n.graphLocalTitle : l10n.graphTitle,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                fontSize: JiyueTokens.fontMd,
                fontWeight: FontWeight.w600,
                color: colors.textPrimary,
              ),
            ),
            Text(
              l10n.graphStats(_subgraph.nodes.length, _subgraph.edges.length),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                fontSize: JiyueTokens.fontXs,
                color: colors.textMuted,
              ),
            ),
          ],
        ),
        actions: [
          Container(
            decoration: BoxDecoration(
              color: (_filterExpanded || _hasActiveFilters)
                  ? colors.active
                  : Colors.transparent,
              borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
            ),
            child: JiyueIconButton(
              colors: colors,
              icon: 'sliders',
              size: 32,
              iconSize: 17,
              tooltip: l10n.graphFilterTooltip,
              onPressed: () =>
                  setState(() => _filterExpanded = !_filterExpanded),
            ),
          ),
          const SizedBox(width: 4),
          Padding(
            padding: const EdgeInsets.only(right: 10),
            child: JiyueIconButton(
              colors: colors,
              icon: 'refresh',
              size: 32,
              iconSize: 17,
              tooltip: l10n.syncButton,
              onPressed: _loading ? null : _loadGraph,
            ),
          ),
        ],
      ),
      body: Column(
        children: [
          if (isLocal) _buildLocalBar(l10n, colors),
          if (_filterExpanded) _buildFilterPanel(l10n, colors, isLocal),
          Expanded(
            child: _loading
                ? Center(child: JiyueSpinner(colors: colors))
                : _subgraph.nodes.isEmpty
                    ? Center(
                        child: Padding(
                          padding: const EdgeInsets.all(24),
                          child: JiyueEmptyState(
                            colors: colors,
                            icon: 'affiliate',
                            title: l10n.graphEmptyTitle,
                            subtitle: l10n.graphEmptySubtitle,
                            action: isLocal
                                ? JiyueButton(
                                    colors: colors,
                                    label: l10n.graphResetGlobal,
                                    icon: 'affiliate',
                                    kind: JiyueButtonKind.secondary,
                                    size: JiyueControlSize.sm,
                                    onPressed: _returnToGlobal,
                                  )
                                : null,
                          ),
                        ),
                      )
                    : _buildCanvasArea(l10n, colors),
          ),
        ],
      ),
        );
      },
    );
  }

  Widget _buildLocalBar(AppLocalizations l10n, JiyueThemeColors colors) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
      decoration: BoxDecoration(
        color: colors.panel,
        border: Border(
          bottom: BorderSide(color: colors.borderSubtle, width: 1),
        ),
      ),
      child: Row(
        children: [
          Expanded(
            child: Row(
              children: [
                JiyueIcon('file-text', color: colors.accent, size: 14),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    _focusTitle(),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: JiyueTokens.fontSm,
                      fontWeight: FontWeight.w600,
                      color: colors.textPrimary,
                    ),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: 8),
          JiyueSegmented(
            colors: colors,
            items: [
              (l10n.graphDepth1, 'focus-2'),
              (l10n.graphDepth2, 'affiliate'),
            ],
            selectedIndex: _localDepth == 2 ? 1 : 0,
            onChanged: (idx) {
              final nextDepth = idx == 1 ? 2 : 1;
              if (nextDepth == _localDepth) return;
              setState(() => _localDepth = nextDepth);
              _recomputeSubgraph(resetView: true);
            },
          ),
          const SizedBox(width: 6),
          JiyueButton(
            colors: colors,
            label: l10n.graphModeGlobal,
            kind: JiyueButtonKind.ghost,
            size: JiyueControlSize.xs,
            onPressed: _returnToGlobal,
          ),
        ],
      ),
    );
  }

  Widget _buildFilterPanel(
    AppLocalizations l10n,
    JiyueThemeColors colors,
    bool isLocal,
  ) {
    final allTags = _fullGraph.tags;
    return Container(
      padding: const EdgeInsets.fromLTRB(12, 10, 12, 10),
      decoration: BoxDecoration(
        color: colors.panel,
        border: Border(
          bottom: BorderSide(color: colors.borderSubtle, width: 1),
        ),
      ),
      child: JiyueSectionCard(
        colors: colors,
        padding: const EdgeInsets.all(10),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            JiyueTextField(
              colors: colors,
              controller: _searchController,
              hintText: l10n.graphSearchHint,
              prefixIcon: 'search',
              suffix: _query.isNotEmpty
                  ? JiyueIconButton(
                      colors: colors,
                      icon: 'x',
                      size: 26,
                      iconSize: 13,
                      onPressed: () {
                        _searchController.clear();
                        setState(() => _query = '');
                        _recomputeSubgraph();
                      },
                    )
                  : null,
              onChanged: (val) {
                setState(() => _query = val);
                _recomputeSubgraph();
              },
            ),
            if (allTags.isNotEmpty) ...[
              const SizedBox(height: 8),
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  children: [
                    JiyueChoiceChip(
                      colors: colors,
                      label: l10n.graphTagAll,
                      selected: _tagFilter == null,
                      onTap: () {
                        if (_tagFilter == null) return;
                        setState(() => _tagFilter = null);
                        _recomputeSubgraph();
                      },
                    ),
                    for (final tag in allTags.take(24)) ...[
                      const SizedBox(width: 6),
                      JiyueChoiceChip(
                        colors: colors,
                        label: tag,
                        icon: 'hash',
                        selected: _tagFilter?.toLowerCase() == tag.toLowerCase(),
                        onTap: () {
                          final next =
                              _tagFilter?.toLowerCase() == tag.toLowerCase()
                                  ? null
                                  : tag;
                          setState(() => _tagFilter = next);
                          _recomputeSubgraph();
                        },
                      ),
                    ],
                  ],
                ),
              ),
            ],
            if (!isLocal) ...[
              const SizedBox(height: 4),
              JiyueSwitchRow(
                colors: colors,
                title: l10n.graphShowIsolated,
                subtitle: l10n.graphShowIsolatedSub,
                value: _showIsolated,
                onChanged: (val) {
                  setState(() => _showIsolated = val);
                  _recomputeSubgraph();
                },
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _buildCanvasArea(AppLocalizations l10n, JiyueThemeColors colors) {
    final selectedNode = (_selectedIndex != null &&
            _selectedIndex! >= 0 &&
            _selectedIndex! < _subgraph.nodes.length)
        ? _subgraph.nodes[_selectedIndex!]
        : null;

    return Stack(
      children: [
        LayoutBuilder(
          builder: (context, constraints) {
            final size = Size(constraints.maxWidth, constraints.maxHeight);
            _lastCanvasSize = size;
            return GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTapUp: _handleCanvasTap,
              onScaleStart: (details) {
                _gestureBaseZoom = _zoom;
                _gestureBasePan = _pan;
                _gestureBaseFocal = details.localFocalPoint;
              },
              onScaleUpdate: (details) {
                if (size.isEmpty) return;
                final center = Offset(size.width * 0.5, size.height * 0.5);
                final nextZoom =
                    (_gestureBaseZoom * details.scale).clamp(_kMinZoom, _kMaxZoom);
                final ratio = nextZoom / _gestureBaseZoom;
                final deltaFocal = details.localFocalPoint - _gestureBaseFocal;
                final nextPan = (_gestureBaseFocal - center) * (1 - ratio) +
                    _gestureBasePan * ratio +
                    deltaFocal;
                setState(() {
                  _zoom = nextZoom;
                  _pan = nextPan;
                });
              },
              child: CustomPaint(
                size: size,
                painter: _GraphPainter(
                  subgraph: _subgraph,
                  positions: _positions,
                  colors: colors,
                  zoom: _zoom,
                  pan: _pan,
                  selectedIndex: _selectedIndex,
                ),
              ),
            );
          },
        ),
        if (_layoutBusy)
          Positioned(
            top: 12,
            left: 12,
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
              decoration: BoxDecoration(
                color: colors.elevated,
                borderRadius: BorderRadius.circular(JiyueTokens.radiusPill),
                border: Border.all(color: colors.borderSubtle, width: 1),
              ),
              child: JiyueSpinner(colors: colors, size: 14, strokeWidth: 2),
            ),
          ),
        Positioned(
          right: 14,
          bottom: selectedNode != null ? 156 : 18,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 4),
            decoration: BoxDecoration(
              color: colors.elevated,
              borderRadius: BorderRadius.circular(JiyueTokens.radiusPill),
              border: Border.all(color: colors.border, width: 1),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                JiyueIconButton(
                  colors: colors,
                  icon: 'minus',
                  size: 32,
                  iconSize: 15,
                  tooltip: l10n.graphZoomOutTooltip,
                  onPressed: () => _setZoom(
                    _zoom / 1.25,
                    focalLocal: _lastCanvasSize.isEmpty
                        ? null
                        : Offset(
                            _lastCanvasSize.width * 0.5,
                            _lastCanvasSize.height * 0.5,
                          ),
                  ),
                ),
                JiyueIconButton(
                  colors: colors,
                  icon: 'focus-2',
                  size: 32,
                  iconSize: 15,
                  tooltip: l10n.graphFitTooltip,
                  onPressed: _resetView,
                ),
                JiyueIconButton(
                  colors: colors,
                  icon: 'plus',
                  size: 32,
                  iconSize: 15,
                  tooltip: l10n.graphZoomInTooltip,
                  onPressed: () => _setZoom(
                    _zoom * 1.25,
                    focalLocal: _lastCanvasSize.isEmpty
                        ? null
                        : Offset(
                            _lastCanvasSize.width * 0.5,
                            _lastCanvasSize.height * 0.5,
                          ),
                  ),
                ),
              ],
            ),
          ),
        ),
        if (selectedNode != null)
          Positioned(
            left: 14,
            right: 14,
            bottom: 14,
            child: SafeArea(
              top: false,
              child: _buildSelectionCard(l10n, colors, selectedNode),
            ),
          ),
      ],
    );
  }

  Widget _buildSelectionCard(
    AppLocalizations l10n,
    JiyueThemeColors colors,
    GraphNodeData node,
  ) {
    final deg = (_selectedIndex != null && _selectedIndex! < _subgraph.degrees.length)
        ? _subgraph.degrees[_selectedIndex!]
        : node.linkCount;
    final folder = node.folder;
    final isCurrentFocus = _focusPath != null &&
        _focusPath!.toLowerCase() == node.path.toLowerCase();

    return Container(
      decoration: BoxDecoration(
        color: colors.elevated,
        borderRadius: BorderRadius.circular(JiyueTokens.radiusLg),
        border: Border.all(color: colors.border, width: 1),
      ),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: [
            Row(
              children: [
                JiyueIcon('file-text', color: colors.accent, size: 16),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    node.title,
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
                  label: l10n.graphNodeLinksCount(deg),
                  tone: deg > 0 ? JiyueBadgeTone.accent : JiyueBadgeTone.neutral,
                ),
                const SizedBox(width: 4),
                JiyueIconButton(
                  colors: colors,
                  icon: 'x',
                  size: 26,
                  iconSize: 13,
                  onPressed: () => setState(() => _selectedIndex = null),
                ),
              ],
            ),
            if (folder.isNotEmpty || node.tags.isNotEmpty) ...[
              const SizedBox(height: 6),
              Wrap(
                spacing: 6,
                runSpacing: 4,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  if (folder.isNotEmpty)
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        JiyueIcon('folder', color: colors.textMuted, size: 12),
                        const SizedBox(width: 3),
                        Text(
                          folder,
                          style: TextStyle(
                            fontSize: JiyueTokens.fontXs,
                            color: colors.textMuted,
                          ),
                        ),
                      ],
                    ),
                  for (final tag in node.tags.take(3))
                    JiyueBadge(
                      colors: colors,
                      label: tag,
                      icon: 'hash',
                      tone: JiyueBadgeTone.neutral,
                    ),
                ],
              ),
            ],
            const SizedBox(height: 10),
            Row(
              children: [
                if (!isCurrentFocus) ...[
                  Expanded(
                    child: JiyueButton(
                      colors: colors,
                      label: l10n.graphFocusLocal,
                      icon: 'affiliate',
                      kind: JiyueButtonKind.secondary,
                      size: JiyueControlSize.sm,
                      expand: true,
                      onPressed: () => _enterLocalGraph(node.path),
                    ),
                  ),
                  const SizedBox(width: 8),
                ],
                Expanded(
                  child: JiyueButton(
                    colors: colors,
                    label: l10n.graphOpenNote,
                    icon: 'file-text',
                    kind: JiyueButtonKind.primary,
                    size: JiyueControlSize.sm,
                    expand: true,
                    onPressed: () => widget.onOpenNote(node.path),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _GraphPainter extends CustomPainter {
  final GraphSubgraph subgraph;
  final List<GraphPoint> positions;
  final JiyueThemeColors colors;
  final double zoom;
  final Offset pan;
  final int? selectedIndex;

  _GraphPainter({
    required this.subgraph,
    required this.positions,
    required this.colors,
    required this.zoom,
    required this.pan,
    required this.selectedIndex,
  });

  Offset _screenPos(int i, Size size) {
    final p = positions[i];
    const pad = 34.0;
    final usableW = math.max(size.width - pad * 2, 1.0);
    final usableH = math.max(size.height - pad * 2, 1.0);
    final base = Offset(pad + p.x * usableW, pad + p.y * usableH);
    final center = Offset(size.width * 0.5, size.height * 0.5);
    return center + (base - center) * zoom + pan;
  }

  double _radiusOf(int i) {
    final deg = i < subgraph.degrees.length ? subgraph.degrees[i] : 0;
    final isFocus = subgraph.focusIndex == i;
    if (deg == 0 && !isFocus) return 4.5;
    final r = 5.5 + math.sqrt(deg.toDouble()) * 2.2;
    return (isFocus ? r + 2.0 : r).clamp(5.5, 13.5);
  }

  @override
  void paint(Canvas canvas, Size size) {
    if (positions.isEmpty || subgraph.nodes.isEmpty) return;

    final n = math.min(subgraph.nodes.length, positions.length);
    final screenPts = List<Offset>.generate(n, (i) => _screenPos(i, size));

    final neighbors = <int>{};
    if (selectedIndex != null && selectedIndex! >= 0 && selectedIndex! < n) {
      neighbors.add(selectedIndex!);
      for (final e in subgraph.edges) {
        if (e.from == selectedIndex) neighbors.add(e.to);
        if (e.to == selectedIndex) neighbors.add(e.from);
      }
    }
    final hasSelection = selectedIndex != null && neighbors.isNotEmpty;

    // 1. Draw edges.
    final normalEdgePaint = Paint()
      ..color = colors.border.withAlpha(hasSelection ? 55 : 175)
      ..strokeWidth = 1.0
      ..style = PaintingStyle.stroke;
    final activeEdgePaint = Paint()
      ..color = colors.accent.withAlpha(220)
      ..strokeWidth = 1.8
      ..style = PaintingStyle.stroke;

    for (final e in subgraph.edges) {
      if (e.from >= n || e.to >= n) continue;
      final isHot =
          hasSelection && (e.from == selectedIndex || e.to == selectedIndex);
      canvas.drawLine(
        screenPts[e.from],
        screenPts[e.to],
        isHot ? activeEdgePaint : normalEdgePaint,
      );
    }

    // 2. Draw nodes.
    for (var i = 0; i < n; i++) {
      final center = screenPts[i];
      final r = _radiusOf(i);
      final isFocus = subgraph.focusIndex == i;
      final isSelected = selectedIndex == i;
      final isNeighbor = hasSelection && neighbors.contains(i);
      final isIsolated = i < subgraph.isolatedFlags.length && subgraph.isolatedFlags[i];

      final dimmed = hasSelection && !isNeighbor;
      if (isFocus || isSelected) {
        canvas.drawCircle(
          center,
          r + 5.5,
          Paint()..color = colors.accent.withAlpha(48),
        );
      }

      final fillColor = isFocus || isSelected
          ? colors.accent
          : isNeighbor
              ? colors.accent.withAlpha(210)
              : isIsolated
                  ? colors.textMuted.withAlpha(dimmed ? 55 : 150)
                  : colors.textSecondary.withAlpha(dimmed ? 65 : 220);

      canvas.drawCircle(center, r, Paint()..color = fillColor);

      if (isFocus || isSelected || !dimmed) {
        canvas.drawCircle(
          center,
          r,
          Paint()
            ..color = isFocus || isSelected ? colors.elevated : colors.canvas
            ..strokeWidth = isFocus || isSelected ? 1.8 : 1.0
            ..style = PaintingStyle.stroke,
        );
      }
    }

    // 3. Draw labels with simple collision avoidance.
    final ranked = List<int>.generate(n, (i) => i)
      ..sort((a, b) => subgraph.degrees[b].compareTo(subgraph.degrees[a]));
    final topSet = ranked.take(_kAlwaysLabeledCount).toSet();
    final isLocal = subgraph.focusIndex != null;
    final placedRects = <Rect>[];

    final drawOrder = <int>[
      if (selectedIndex != null && selectedIndex! < n) selectedIndex!,
      if (subgraph.focusIndex != null &&
          subgraph.focusIndex! < n &&
          subgraph.focusIndex != selectedIndex)
        subgraph.focusIndex!,
      ...ranked.where((i) => i != selectedIndex && i != subgraph.focusIndex),
    ];

    for (final i in drawOrder) {
      final mustShow = isLocal ||
          i == selectedIndex ||
          i == subgraph.focusIndex ||
          (hasSelection && neighbors.contains(i)) ||
          topSet.contains(i) ||
          zoom >= 1.35;
      if (!mustShow) continue;

      final pos = screenPts[i];
      final r = _radiusOf(i);
      if (pos.dx < -40 ||
          pos.dx > size.width + 40 ||
          pos.dy < -24 ||
          pos.dy > size.height + 24) {
        continue;
      }

      final title = subgraph.nodes[i].title;
      final label = title.length > 18 ? '${title.substring(0, 17)}…' : title;
      final isHot = i == selectedIndex || i == subgraph.focusIndex;
      final dimmed = hasSelection && !neighbors.contains(i);

      final tp = TextPainter(
        text: TextSpan(
          text: label,
          style: TextStyle(
            fontSize: isHot ? 12.0 : 10.5,
            fontWeight: isHot ? FontWeight.w600 : FontWeight.w400,
            color: isHot
                ? colors.textPrimary
                : colors.textSecondary.withAlpha(dimmed ? 80 : 230),
          ),
        ),
        maxLines: 1,
        textDirection: TextDirection.ltr,
      )..layout(maxWidth: 140);

      final rect = Rect.fromLTWH(
        pos.dx - tp.width * 0.5,
        pos.dy + r + 4.0,
        tp.width,
        tp.height,
      );

      final collides = !isHot &&
          placedRects.any((existing) => existing.inflate(2).overlaps(rect));
      if (collides) continue;

      placedRects.add(rect);
      tp.paint(canvas, rect.topLeft);
    }
  }

  @override
  bool shouldRepaint(covariant _GraphPainter oldDelegate) {
    return oldDelegate.subgraph != subgraph ||
        oldDelegate.positions != positions ||
        oldDelegate.colors != colors ||
        oldDelegate.zoom != zoom ||
        oldDelegate.pan != pan ||
        oldDelegate.selectedIndex != selectedIndex;
  }
}
