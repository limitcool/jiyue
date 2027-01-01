import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jiyue_mobile/bridge/vault_service.dart';
import 'package:jiyue_mobile/l10n/app_localizations.dart';
import 'package:jiyue_mobile/models/graph_data.dart';
import 'package:jiyue_mobile/services/graph_layout.dart';
import 'package:jiyue_mobile/theme/jiyue_theme.dart';
import 'package:jiyue_mobile/theme/theme_provider.dart';
import 'package:jiyue_mobile/views/graph_page.dart';
import 'package:shared_preferences/shared_preferences.dart';

void main() {
  group('Graph data & filtering', () {
    final sample = KnowledgeGraphData.fromJson({
      'nodes': [
        {
          'path': 'Alpha.md',
          'title': 'Alpha',
          'tags': ['#design', 'rust'],
          'link_count': 2,
        },
        {
          'path': 'folder/Beta.md',
          'title': 'Beta',
          'tags': ['rust'],
          'link_count': 2,
        },
        {
          'path': 'Gamma.md',
          'title': 'Gamma',
          'tags': ['notes'],
          'link_count': 1,
        },
        {
          'path': 'Isolated.md',
          'title': 'Isolated',
          'tags': ['notes'],
          'link_count': 0,
        },
      ],
      'edges': [
        {'from': 0, 'to': 1},
        {'from': 1, 'to': 2},
        {'from': 0, 'to': 0}, // self-loop filtered out
        {'from': 1, 'to': 99}, // out-of-range filtered out
      ],
      'tags': ['#rust', 'design', 'notes', 'Rust'],
    });

    test('fromJson sanitizes tags and drops invalid edges', () {
      expect(sample.nodes.length, 4);
      expect(sample.edges.length, 2);
      expect(sample.tags, ['design', 'notes', 'rust']);
      expect(sample.nodes[1].folder, 'folder');
      expect(sample.nodes[0].folder, '');
    });

    test('global filter hides isolated notes and filters by tag and query', () {
      final noIso = filterGraph(sample, showIsolated: false);
      expect(noIso.nodes.map((n) => n.title).toList(), ['Alpha', 'Beta', 'Gamma']);
      expect(noIso.edges.length, 2);

      final byTag = filterGraph(sample, tagFilter: '#rust', showIsolated: true);
      expect(byTag.nodes.map((n) => n.title).toList(), ['Alpha', 'Beta']);
      expect(byTag.edges.length, 1);

      final byQuery = filterGraph(sample, query: 'gam', showIsolated: true);
      expect(byQuery.nodes.map((n) => n.title).toList(), ['Gamma']);
    });

    test('local graph extracts 1-hop and 2-hop neighborhoods', () {
      final hop1 = filterGraph(sample, focusPath: 'Alpha.md', localDepth: 1);
      expect(hop1.nodes.map((n) => n.title).toList(), ['Alpha', 'Beta']);
      expect(hop1.focusIndex, 0);
      expect(hop1.edges.length, 1);

      final hop2 = filterGraph(sample, focusPath: 'Alpha.md', localDepth: 2);
      expect(hop2.nodes.map((n) => n.title).toList(), ['Alpha', 'Beta', 'Gamma']);
      expect(hop2.focusIndex, 0);
      expect(hop2.edges.length, 2);
    });
  });

  group('Force-directed layout', () {
    test('handles empty and single node', () {
      expect(computeForceLayout(0, const []), isEmpty);
      final single = computeForceLayout(1, const []);
      expect(single.length, 1);
      expect(single.first.x, 0.5);
      expect(single.first.y, 0.5);
    });

    test('is deterministic and keeps positions normalized with isolated strip', () {
      const edges = [(0, 1), (1, 2), (2, 0)];
      final p1 = computeForceLayout(5, edges);
      final p2 = computeForceLayout(5, edges);
      expect(p1.length, 5);
      for (var i = 0; i < 5; i++) {
        expect(p1[i].x, p2[i].x);
        expect(p1[i].y, p2[i].y);
        expect(p1[i].x, inInclusiveRange(0.0, 1.0));
        expect(p1[i].y, inInclusiveRange(0.0, 1.0));
      }
      // Isolated nodes sit below the connected component strip.
      expect(p1[3].y, greaterThan(0.8));
      expect(p1[4].y, greaterThan(0.8));
    });
  });

  group('VaultService pure-Dart graph fallback & GraphPage widget', () {
    test('getGraph builds nodes, edges, and tags from markdown files', () async {
      SharedPreferences.setMockInitialValues({});
      final tempDir = await Directory.systemTemp.createTemp('jiyue_graph_test_');
      try {
        await File('${tempDir.path}/A.md')
            .writeAsString('# A\n\nLink to [[B]] and [C](sub/C.md) #alpha\n');
        await Directory('${tempDir.path}/sub').create();
        await File('${tempDir.path}/sub/C.md')
            .writeAsString('# C\n\nBack to [[A]] #beta\n');
        await File('${tempDir.path}/B.md').writeAsString('# B\n\nPlain body.\n');
        await File('${tempDir.path}/Lonely.md')
            .writeAsString('# Lonely\n\nNo links #beta\n');

        final service = VaultService.testable();
        try {
          await service.openExternalVault(tempDir.path, name: 'TestGraph');
          final graph = await service.getGraph();
          expect(graph.nodes.length, 4);
          expect(graph.edges.length, 2); // A-B, A-C (deduped A<->C)
          expect(graph.tags, ['alpha', 'beta']);

          final lonely = graph.nodes.firstWhere((n) => n.title == 'Lonely');
          expect(lonely.linkCount, 0);
        } finally {
          service.dispose();
        }
      } finally {
        await tempDir.delete(recursive: true);
      }
    });

    testWidgets('GraphPage renders across Ink/Paper and switches local depth and filter panel',
        (tester) async {
      SharedPreferences.setMockInitialValues({});
      final tempDir = Directory.systemTemp.createTempSync('jiyue_graph_ui_');
      final service = VaultService.testable();
      final themeProvider = ThemeProvider();
      addTearDown(() {
        service.dispose();
        if (tempDir.existsSync()) {
          tempDir.deleteSync(recursive: true);
        }
      });

      late KnowledgeGraphData loadedGraph;
      await tester.runAsync(() async {
        File('${tempDir.path}/A.md').writeAsStringSync('# A\n\n[[B]] #tag1\n');
        File('${tempDir.path}/B.md').writeAsStringSync('# B\n\n[[C]] #tag2\n');
        File('${tempDir.path}/C.md').writeAsStringSync('# C\n\nEnd\n');
        File('${tempDir.path}/Lonely.md').writeAsStringSync('# Lonely\n');
        await service.openExternalVault(tempDir.path, name: 'UI');
        loadedGraph = await service.getGraph();
        await themeProvider.setTheme(JiyueThemeId.ink);
      });
      expect(loadedGraph.nodes.length, 4);
      expect(loadedGraph.edges.length, 2);

      await tester.pumpWidget(
        MaterialApp(
          locale: const Locale('zh'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: GraphPage(
            vaultService: service,
            themeProvider: themeProvider,
            initialFocusPath: 'A.md',
            initialGraph: loadedGraph,
            onOpenNote: (_) {},
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(tester.takeException(), isNull);
      expect(find.text('局部图谱'), findsOneWidget);
      expect(find.text('2 节点 · 1 连线'), findsOneWidget);

      await tester.tap(find.text('2 跳'));
      await tester.pumpAndSettle();
      expect(find.text('3 节点 · 2 连线'), findsOneWidget);

      await tester.tap(find.text('全局'));
      await tester.pumpAndSettle();
      expect(find.text('知识图谱'), findsOneWidget);
      expect(find.text('4 节点 · 2 连线'), findsOneWidget);

      await tester.tap(find.byTooltip('筛选与选项'));
      await tester.pumpAndSettle();
      expect(find.text('显示孤立笔记'), findsOneWidget);

      await tester.tap(find.text('tag1'));
      await tester.pumpAndSettle();
      expect(find.text('1 节点 · 0 连线'), findsOneWidget);

      await tester.tap(find.text('全部标签'));
      await tester.pumpAndSettle();
      expect(find.text('4 节点 · 2 连线'), findsOneWidget);

      await tester.tap(find.text('显示孤立笔记'));
      await tester.pumpAndSettle();
      expect(find.text('3 节点 · 2 连线'), findsOneWidget);

      await tester.runAsync(
        () => themeProvider.setTheme(JiyueThemeId.paper),
      );
      await tester.pumpAndSettle();
      expect(find.text('知识图谱'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
