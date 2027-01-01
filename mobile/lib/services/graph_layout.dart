import 'dart:isolate';
import 'dart:math' as math;

/// Normalized 2D node position in `[0, 1] x [0, 1]`.
class GraphPoint {
  final double x;
  final double y;

  const GraphPoint(this.x, this.y);
}

List<GraphPoint> _goldenSpiral(int n) {
  return List<GraphPoint>.generate(n, (i) {
    final r = 0.4 * math.sqrt((i + 0.5) / n);
    final theta = i * 2.399963;
    return GraphPoint(0.5 + r * math.cos(theta), 0.5 + r * math.sin(theta));
  });
}

List<GraphPoint> _runFrCore(
  int n,
  List<(int, int)> edges, {
  int? focusIndex,
}) {
  if (n <= 0) return const [];
  if (n == 1) return const [GraphPoint(0.5, 0.5)];

  final xs = List<double>.filled(n, 0.5);
  final ys = List<double>.filled(n, 0.5);
  final start = _goldenSpiral(n);
  for (var i = 0; i < n; i++) {
    xs[i] = start[i].x;
    ys[i] = start[i].y;
  }
  if (focusIndex != null && focusIndex >= 0 && focusIndex < n) {
    xs[focusIndex] = 0.5;
    ys[focusIndex] = 0.5;
  }

  final k = 1.0 / math.sqrt(n);
  final k2 = k * k;
  final iters = (24000 ~/ n).clamp(60, 260);
  const t0 = 0.1;
  const gravity = 0.05;
  final dxArr = List<double>.filled(n, 0.0);
  final dyArr = List<double>.filled(n, 0.0);

  for (var it = 0; it < iters; it++) {
    final temp = t0 * (1.0 - it / iters) + 1e-4;
    dxArr.fillRange(0, n, 0.0);
    dyArr.fillRange(0, n, 0.0);

    // Pairwise repulsion.
    for (var i = 0; i < n; i++) {
      for (var j = i + 1; j < n; j++) {
        final dx = xs[i] - xs[j];
        final dy = ys[i] - ys[j];
        final d2 = math.max(dx * dx + dy * dy, 1e-6);
        final f = k2 / d2;
        dxArr[i] += dx * f;
        dyArr[i] += dy * f;
        dxArr[j] -= dx * f;
        dyArr[j] -= dy * f;
      }
    }

    // Spring attraction along edges.
    for (final (u, v) in edges) {
      if (u < 0 || u >= n || v < 0 || v >= n || u == v) continue;
      final dx = xs[u] - xs[v];
      final dy = ys[u] - ys[v];
      final d = math.max(math.sqrt(dx * dx + dy * dy), 1e-4);
      final f = d / k;
      final fx = (dx / d) * f;
      final fy = (dy / d) * f;
      dxArr[u] -= fx;
      dyArr[u] -= fy;
      dxArr[v] += fx;
      dyArr[v] += fy;
    }

    // Gentle centre gravity (stronger anchor for local-graph focus node).
    for (var i = 0; i < n; i++) {
      final g = (focusIndex == i) ? 0.65 : gravity;
      dxArr[i] -= (xs[i] - 0.5) * g;
      dyArr[i] -= (ys[i] - 0.5) * g;
    }

    for (var i = 0; i < n; i++) {
      final mag = math.sqrt(dxArr[i] * dxArr[i] + dyArr[i] * dyArr[i]);
      if (mag > 1e-9) {
        final step = math.min(mag, temp);
        xs[i] += (dxArr[i] / mag) * step;
        ys[i] += (dyArr[i] / mag) * step;
      }
    }
    if (focusIndex != null && focusIndex >= 0 && focusIndex < n) {
      xs[focusIndex] = 0.5;
      ys[focusIndex] = 0.5;
    }
  }

  var minX = xs[0];
  var maxX = xs[0];
  var minY = ys[0];
  var maxY = ys[0];
  for (var i = 1; i < n; i++) {
    if (xs[i] < minX) minX = xs[i];
    if (xs[i] > maxX) maxX = xs[i];
    if (ys[i] < minY) minY = ys[i];
    if (ys[i] > maxY) maxY = ys[i];
  }
  final span = math.max(math.max(maxX - minX, maxY - minY), 1e-4);
  final padX = (1.0 - (maxX - minX) / span) * 0.5;
  final padY = (1.0 - (maxY - minY) / span) * 0.5;

  return List<GraphPoint>.generate(n, (i) {
    final nx = (xs[i] - minX) / span + padX;
    final ny = (ys[i] - minY) / span + padY;
    return GraphPoint(nx.clamp(0.06, 0.94), ny.clamp(0.06, 0.94));
  });
}

/// Computes a deterministic Fruchterman-Reingold layout normalized to `[0, 1]`.
///
/// In global mode, connected nodes occupy the main upper area while isolated
/// notes are neatly arranged along a bottom strip so they never distort spring
/// spacing. When every node is isolated, all nodes spread across the full plane.
List<GraphPoint> computeForceLayout(
  int nodeCount,
  List<(int, int)> edges, {
  int? focusIndex,
}) {
  if (nodeCount <= 0) return const [];
  if (nodeCount == 1) return const [GraphPoint(0.5, 0.5)];

  if (focusIndex != null) {
    return _runFrCore(nodeCount, edges, focusIndex: focusIndex);
  }

  final hasEdge = List<bool>.filled(nodeCount, false);
  for (final (u, v) in edges) {
    if (u >= 0 && u < nodeCount && v >= 0 && v < nodeCount && u != v) {
      hasEdge[u] = true;
      hasEdge[v] = true;
    }
  }

  final connected = <int>[];
  final isolated = <int>[];
  for (var i = 0; i < nodeCount; i++) {
    if (hasEdge[i]) {
      connected.add(i);
    } else {
      isolated.add(i);
    }
  }

  if (connected.isEmpty) {
    final spiral = _goldenSpiral(nodeCount);
    return spiral
        .map((p) => GraphPoint(p.x.clamp(0.08, 0.92), p.y.clamp(0.08, 0.92)))
        .toList();
  }

  if (isolated.isEmpty) {
    return _runFrCore(nodeCount, edges);
  }

  final remap = <int, int>{};
  for (var i = 0; i < connected.length; i++) {
    remap[connected[i]] = i;
  }
  final subEdges = <(int, int)>[];
  for (final (u, v) in edges) {
    final ru = remap[u];
    final rv = remap[v];
    if (ru != null && rv != null && ru != rv) {
      subEdges.add((ru, rv));
    }
  }

  final mainPos = _runFrCore(connected.length, subEdges);
  final out = List<GraphPoint>.filled(nodeCount, const GraphPoint(0.5, 0.5));
  for (var i = 0; i < connected.length; i++) {
    final p = mainPos[i];
    out[connected[i]] = GraphPoint(
      0.08 + p.x * 0.84,
      0.08 + p.y * 0.72,
    );
  }

  final isoCount = isolated.length;
  final cols = math.min(isoCount, 8);
  final rows = (isoCount / cols).ceil();
  for (var idx = 0; idx < isoCount; idx++) {
    final r = idx ~/ cols;
    final c = idx % cols;
    final rowCount = r == rows - 1 ? isoCount - r * cols : cols;
    final x = rowCount <= 1 ? 0.5 : 0.14 + (c / (rowCount - 1)) * 0.72;
    final y = rows <= 1 ? 0.90 : 0.87 + (r / (rows - 1)) * 0.07;
    out[isolated[idx]] = GraphPoint(x, y);
  }

  return out;
}

/// Runs [computeForceLayout] off the UI isolate when [nodeCount] exceeds 40.
Future<List<GraphPoint>> computeForceLayoutAsync(
  int nodeCount,
  List<(int, int)> edges, {
  int? focusIndex,
}) {
  if (nodeCount <= 40) {
    return Future.value(
      computeForceLayout(nodeCount, edges, focusIndex: focusIndex),
    );
  }
  final edgeCopy = List<(int, int)>.from(edges);
  return Isolate.run(
    () => computeForceLayout(nodeCount, edgeCopy, focusIndex: focusIndex),
  );
}
