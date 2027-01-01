import 'dart:collection';

/// Normalizes a tag by trimming whitespace and leading `#` markers.
String normalizeGraphTag(String raw) {
  var s = raw.trim();
  while (s.startsWith('#')) {
    s = s.substring(1).trim();
  }
  return s;
}

/// A single node inside the vault knowledge graph.
class GraphNodeData {
  final String path;
  final String title;
  final List<String> tags;
  final int linkCount;

  const GraphNodeData({
    required this.path,
    required this.title,
    this.tags = const [],
    this.linkCount = 0,
  });

  /// Returns the parent vault-relative folder path, or empty string at root.
  String get folder {
    final norm = path.replaceAll('\\', '/');
    final idx = norm.lastIndexOf('/');
    if (idx <= 0) return '';
    return norm.substring(0, idx);
  }

  factory GraphNodeData.fromJson(Map<String, dynamic> json) {
    final rawTags = json['tags'] as List<dynamic>? ?? const [];
    final normalizedTags = <String>[];
    for (final t in rawTags) {
      final clean = normalizeGraphTag(t.toString());
      if (clean.isNotEmpty &&
          !normalizedTags.any((x) => x.toLowerCase() == clean.toLowerCase())) {
        normalizedTags.add(clean);
      }
    }
    return GraphNodeData(
      path: (json['path'] as String? ?? '').replaceAll('\\', '/'),
      title: json['title'] as String? ?? '',
      tags: normalizedTags,
      linkCount: (json['link_count'] as num?)?.toInt() ?? 0,
    );
  }
}

/// A directed/undirected edge connecting indices into `nodes`.
class GraphEdgeData {
  final int from;
  final int to;

  const GraphEdgeData({required this.from, required this.to});

  factory GraphEdgeData.fromJson(Map<String, dynamic> json) {
    return GraphEdgeData(
      from: (json['from'] as num?)?.toInt() ?? 0,
      to: (json['to'] as num?)?.toInt() ?? 0,
    );
  }
}

/// Complete knowledge graph returned by Rust FFI or Dart fallback.
class KnowledgeGraphData {
  final List<GraphNodeData> nodes;
  final List<GraphEdgeData> edges;
  final List<String> tags;

  const KnowledgeGraphData({
    required this.nodes,
    required this.edges,
    this.tags = const [],
  });

  const KnowledgeGraphData.empty()
    : nodes = const [],
      edges = const [],
      tags = const [];

  factory KnowledgeGraphData.fromJson(Map<String, dynamic> json) {
    final rawNodes = json['nodes'] as List<dynamic>? ?? const [];
    final rawEdges = json['edges'] as List<dynamic>? ?? const [];
    final rawTags = json['tags'] as List<dynamic>? ?? const [];

    final nodes = rawNodes
        .whereType<Map<String, dynamic>>()
        .map(GraphNodeData.fromJson)
        .toList();
    final nodeCount = nodes.length;
    final edges = <GraphEdgeData>[];
    for (final raw in rawEdges.whereType<Map<String, dynamic>>()) {
      final edge = GraphEdgeData.fromJson(raw);
      if (edge.from >= 0 &&
          edge.from < nodeCount &&
          edge.to >= 0 &&
          edge.to < nodeCount &&
          edge.from != edge.to) {
        edges.add(edge);
      }
    }

    final tagSet = <String>{};
    final tags = <String>[];
    for (final t in rawTags) {
      final clean = normalizeGraphTag(t.toString());
      if (clean.isNotEmpty && tagSet.add(clean.toLowerCase())) {
        tags.add(clean);
      }
    }
    tags.sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase()));

    return KnowledgeGraphData(nodes: nodes, edges: edges, tags: tags);
  }
}

/// Filtered, re-indexed graph slice ready for layout and rendering.
class GraphSubgraph {
  final List<GraphNodeData> nodes;
  final List<GraphEdgeData> edges;
  final int? focusIndex;
  final List<int> degrees;
  final List<bool> isolatedFlags;

  const GraphSubgraph({
    required this.nodes,
    required this.edges,
    this.focusIndex,
    required this.degrees,
    required this.isolatedFlags,
  });

  const GraphSubgraph.empty()
    : nodes = const [],
      edges = const [],
      focusIndex = null,
      degrees = const [],
      isolatedFlags = const [];
}

/// Filters a full [KnowledgeGraphData] into a re-indexed [GraphSubgraph].
///
/// - When [focusPath] is non-empty, runs undirected BFS up to [localDepth] hops
///   (clamped to `1..2`) and always keeps the focal node.
/// - Applies case-insensitive [query] (title/path/tags) and [tagFilter] filters.
/// - In global mode, hides zero-degree nodes when [showIsolated] is `false`.
GraphSubgraph filterGraph(
  KnowledgeGraphData graph, {
  String? focusPath,
  int localDepth = 1,
  String query = '',
  String? tagFilter,
  bool showIsolated = true,
}) {
  final n = graph.nodes.length;
  if (n == 0) return const GraphSubgraph.empty();

  final adj = List<Set<int>>.generate(n, (_) => <int>{});
  for (final e in graph.edges) {
    if (e.from >= 0 && e.from < n && e.to >= 0 && e.to < n && e.from != e.to) {
      adj[e.from].add(e.to);
      adj[e.to].add(e.from);
    }
  }

  final normFocus = focusPath?.replaceAll('\\', '/').trim();
  int? origFocus;
  Set<int>? allowed;
  if (normFocus != null && normFocus.isNotEmpty) {
    final targetLower = normFocus.toLowerCase();
    for (var i = 0; i < n; i++) {
      if (graph.nodes[i].path.replaceAll('\\', '/').toLowerCase() ==
          targetLower) {
        origFocus = i;
        break;
      }
    }
    if (origFocus == null) return const GraphSubgraph.empty();

    final maxDepth = localDepth.clamp(1, 2);
    final visited = <int>{origFocus};
    final queue = Queue<(int, int)>()..add((origFocus, 0));
    while (queue.isNotEmpty) {
      final (cur, depth) = queue.removeFirst();
      if (depth >= maxDepth) continue;
      for (final next in adj[cur]) {
        if (visited.add(next)) {
          queue.add((next, depth + 1));
        }
      }
    }
    allowed = visited;
  }

  final q = query.trim().toLowerCase();
  final cleanTag = tagFilter == null ? '' : normalizeGraphTag(tagFilter).toLowerCase();

  bool matchesFilters(int idx) {
    if (origFocus != null && idx == origFocus) return true;
    final node = graph.nodes[idx];
    if (cleanTag.isNotEmpty) {
      final hasTag = node.tags.any((t) => normalizeGraphTag(t).toLowerCase() == cleanTag);
      if (!hasTag) return false;
    }
    if (q.isNotEmpty) {
      final inTitle = node.title.toLowerCase().contains(q);
      final inPath = node.path.toLowerCase().contains(q);
      final inTags = node.tags.any((t) => t.toLowerCase().contains(q));
      if (!inTitle && !inPath && !inTags) return false;
    }
    return true;
  }

  final keptSet = <int>{};
  for (var i = 0; i < n; i++) {
    if (allowed != null && !allowed.contains(i)) continue;
    if (matchesFilters(i)) {
      keptSet.add(i);
    }
  }

  if (origFocus == null && !showIsolated) {
    keptSet.removeWhere((idx) {
      for (final neighbor in adj[idx]) {
        if (keptSet.contains(neighbor)) return false;
      }
      return true;
    });
  }

  final keptList = keptSet.toList()..sort();
  if (keptList.isEmpty) return const GraphSubgraph.empty();

  final remap = <int, int>{};
  for (var i = 0; i < keptList.length; i++) {
    remap[keptList[i]] = i;
  }

  final subNodes = keptList.map((i) => graph.nodes[i]).toList();
  final subEdges = <GraphEdgeData>[];
  final seenEdge = <String>{};
  final degrees = List<int>.filled(subNodes.length, 0);

  for (final e in graph.edges) {
    final u = remap[e.from];
    final v = remap[e.to];
    if (u == null || v == null || u == v) continue;
    final a = u < v ? u : v;
    final b = u < v ? v : u;
    if (seenEdge.add('$a:$b')) {
      subEdges.add(GraphEdgeData(from: u, to: v));
      degrees[u]++;
      degrees[v]++;
    }
  }

  final isolatedFlags = degrees.map((d) => d == 0).toList();
  final newFocus = origFocus == null ? null : remap[origFocus];

  return GraphSubgraph(
    nodes: subNodes,
    edges: subEdges,
    focusIndex: newFocus,
    degrees: degrees,
    isolatedFlags: isolatedFlags,
  );
}
