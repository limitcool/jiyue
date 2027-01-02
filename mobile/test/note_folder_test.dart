import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jiyue_mobile/bridge/vault_service.dart';
import 'package:jiyue_mobile/l10n/app_localizations.dart';
import 'package:jiyue_mobile/models/note.dart';
import 'package:jiyue_mobile/models/note_folder.dart';
import 'package:jiyue_mobile/theme/jiyue_theme.dart';
import 'package:jiyue_mobile/theme/theme_provider.dart';
import 'package:jiyue_mobile/views/vault_page.dart';
import 'package:jiyue_mobile/widgets/jiyue_controls.dart';
import 'package:jiyue_mobile/widgets/note_card.dart';
import 'package:shared_preferences/shared_preferences.dart';

NoteSummary _note(String path, {String title = '', List<String> tags = const []}) {
  final name = title.isEmpty ? path.split('/').last.replaceAll('.md', '') : title;
  return NoteSummary(
    id: path,
    title: name,
    path: path,
    preview: '',
    tags: tags,
    modifiedMs: 1700000000000,
  );
}

void main() {
  group('note_folder helpers', () {
    test('normalizes separators and resolves folder / parent paths', () {
      expect(noteFolderOf('README.md'), '');
      expect(noteFolderOf('Android/生命周期.md'), 'Android');
      expect(noteFolderOf(r'工作\Android\Jetpack\生命周期.md'), '工作/Android/Jetpack');
      expect(noteFolderOf('/notes/a.md'), 'notes');

      expect(parentFolderOf('工作/Android/Jetpack'), '工作/Android');
      expect(parentFolderOf('工作'), '');
      expect(parentFolderOf(''), '');
    });

    test('buildFolderListing groups subfolders with recursive counts and sorts names', () {
      final notes = [
        _note('root.md'),
        _note('工作/a.md'),
        _note('工作/项目/b.md'),
        _note('工作/项目/c.md'),
        _note('Android/d.md'),
      ];

      expect(hasAnyFolders(notes), isTrue);
      expect(hasAnyFolders([_note('only-root.md')]), isFalse);

      final root = buildFolderListing(notes, '');
      expect(root.subfolders.map((f) => f.name).toList(), ['Android', '工作']);
      expect(root.subfolders.map((f) => f.noteCount).toList(), [1, 3]);
      expect(root.directNotes.map((n) => n.path).toList(), ['root.md']);

      final work = buildFolderListing(notes, '工作');
      expect(work.subfolders.map((f) => f.path).toList(), ['工作/项目']);
      expect(work.subfolders.single.noteCount, 2);
      expect(work.directNotes.map((n) => n.path).toList(), ['工作/a.md']);

      final missing = buildFolderListing(notes, '已删除目录');
      expect(missing.isEmpty, isTrue);
    });
  });

  group('NoteCard folder badge', () {
    testWidgets('shows folder path only when showFolderBadge is true for nested notes', (tester) async {
      final nested = _note('Android/Lifecycle/Fragment.md');
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Column(
              children: [
                NoteCard(
                  note: nested,
                  colors: JiyueThemeColors.ink,
                  onTap: () {},
                ),
                NoteCard(
                  note: nested,
                  colors: JiyueThemeColors.ink,
                  showFolderBadge: true,
                  onTap: () {},
                ),
              ],
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Android/Lifecycle'), findsOneWidget);
    });
  });

  group('VaultPage folder browsing', () {
    testWidgets('groups notes by folder, navigates subfolders/breadcrumbs, toggles flat mode, and shows folder badge in search', (tester) async {
      SharedPreferences.setMockInitialValues({});
      final tempDir = Directory.systemTemp.createTempSync('jiyue_vault_folder_test');
      final service = VaultService.testable();
      final themeProvider = ThemeProvider();
      addTearDown(() async {
        if (tempDir.existsSync()) {
          tempDir.deleteSync(recursive: true);
        }
      });

      await tester.runAsync(() async {
        File('${tempDir.path}/README.md').writeAsStringSync('# 根目录索引\n\n首页说明');
        Directory('${tempDir.path}/Android/Lifecycle').createSync(recursive: true);
        File('${tempDir.path}/Android/Overview.md')
            .writeAsStringSync('# Android 总览\n\n#Android 架构简介');
        File('${tempDir.path}/Android/Lifecycle/Fragment.md')
            .writeAsStringSync('# Fragment 生命周期\n\n详细回调');
        Directory('${tempDir.path}/工作').createSync(recursive: true);
        File('${tempDir.path}/工作/周报.md').writeAsStringSync('# 本周周报\n\n进度');
        await service.init(tempDir.path);
      });

      tester.view.physicalSize = const Size(1170, 2532);
      tester.view.devicePixelRatio = 3.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      await tester.pumpWidget(
        MaterialApp(
          locale: const Locale('zh'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: VaultPage(
            themeProvider: themeProvider,
            vaultService: service,
          ),
        ),
      );
      // Trigger refresh in real async zone so dart:io directory scan completes on Flutter 3.50+.
      await tester.runAsync(() async {
        service.notifyListeners();
        await Future<void>.delayed(const Duration(milliseconds: 100));
      });
      await tester.pumpAndSettle();

      // 1. Root folder view: shows top-level folders with recursive counts and root note only.
      final androidFolderCard = find.descendant(
        of: find.byType(JiyueSectionCard),
        matching: find.text('Android'),
      );
      expect(androidFolderCard, findsOneWidget);
      expect(find.text('2 篇'), findsOneWidget);
      expect(find.text('工作'), findsOneWidget);
      expect(find.text('1 篇'), findsOneWidget);
      expect(find.text('README'), findsOneWidget);
      expect(find.text('Fragment'), findsNothing);
      expect(find.text('周报'), findsNothing);
      expect(tester.takeException(), isNull);

      // 2. Enter "Android": shows breadcrumb + nested "Lifecycle" folder + direct "Overview" note.
      await tester.tap(androidFolderCard);
      await tester.pumpAndSettle();
      expect(find.text('根目录'), findsOneWidget);
      expect(find.text('Android (1 文件夹 · 1 篇)'), findsOneWidget);
      expect(find.text('Lifecycle'), findsOneWidget);
      expect(find.text('Overview'), findsOneWidget);
      expect(find.text('Fragment'), findsNothing);
      expect(find.text('README'), findsNothing);
      expect(tester.takeException(), isNull);

      // 3. Enter "Lifecycle": shows deepest note.
      await tester.tap(find.text('Lifecycle'));
      await tester.pumpAndSettle();
      expect(find.text('Lifecycle (1 篇)'), findsOneWidget);
      expect(find.text('Fragment'), findsOneWidget);
      expect(find.text('Overview'), findsNothing);
      expect(tester.takeException(), isNull);

      // 4. Android system back button pops one folder level ("Lifecycle" -> "Android").
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(find.text('Android (1 文件夹 · 1 篇)'), findsOneWidget);
      expect(find.text('Overview'), findsOneWidget);
      expect(find.text('Fragment'), findsNothing);

      // 5. Tap "根目录" in breadcrumb: returns cleanly to vault root.
      await tester.tap(find.text('根目录'));
      await tester.pumpAndSettle();
      expect(androidFolderCard, findsOneWidget);
      expect(find.text('工作'), findsOneWidget);
      expect(find.text('README'), findsOneWidget);
      expect(find.text('Fragment'), findsNothing);

      // 6. Toggle to flat mode ("文件夹" -> "平铺"): shows all notes directly with folder badges.
      await tester.tap(find.text('文件夹'));
      await tester.pumpAndSettle();
      expect(find.text('平铺'), findsOneWidget);
      expect(find.text('Fragment'), findsOneWidget);
      expect(find.text('Overview'), findsOneWidget);
      expect(find.text('周报'), findsOneWidget);
      expect(find.text('Android/Lifecycle'), findsOneWidget);
      expect(tester.takeException(), isNull);

      // 7. Toggle back to folder mode.
      await tester.tap(find.text('平铺'));
      await tester.pumpAndSettle();
      expect(find.text('文件夹'), findsOneWidget);
      expect(find.text('Fragment'), findsNothing);

      // 8. Search switches to flat results with folder badge.
      await tester.enterText(find.byType(TextField), 'Fragment');
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 50)));
      await tester.pumpAndSettle();
      expect(
        find.descendant(
          of: find.byType(NoteCard),
          matching: find.text('Fragment'),
        ),
        findsOneWidget,
      );
      expect(find.text('Android/Lifecycle'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });

    testWidgets('FolderDrawer opens from sidebar button, expands nested tree, and switches folders', (tester) async {
      SharedPreferences.setMockInitialValues({});
      final tempDir = Directory.systemTemp.createTempSync('jiyue_drawer_test');
      final service = VaultService.testable();
      final themeProvider = ThemeProvider();
      addTearDown(() {
        if (tempDir.existsSync()) {
          tempDir.deleteSync(recursive: true);
        }
      });

      await tester.runAsync(() async {
        File('${tempDir.path}/README.md').writeAsStringSync('# 首页\n\n根目录说明');
        Directory('${tempDir.path}/Android/Lifecycle').createSync(recursive: true);
        File('${tempDir.path}/Android/Overview.md').writeAsStringSync('# 总览\n\n正文');
        File('${tempDir.path}/Android/Lifecycle/Fragment.md').writeAsStringSync('# Fragment\n\n正文');
        await service.init(tempDir.path);
      });

      tester.view.physicalSize = const Size(1170, 2532);
      tester.view.devicePixelRatio = 3.0;
      addTearDown(tester.view.resetPhysicalSize);
      addTearDown(tester.view.resetDevicePixelRatio);

      await tester.pumpWidget(
        MaterialApp(
          locale: const Locale('zh'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: VaultPage(
            themeProvider: themeProvider,
            vaultService: service,
          ),
        ),
      );
      // Trigger refresh in real async zone so dart:io directory scan completes on Flutter 3.50+.
      await tester.runAsync(() async {
        service.notifyListeners();
        await Future<void>.delayed(const Duration(milliseconds: 100));
      });
      await tester.pumpAndSettle();

      // Open drawer via AppBar sidebar button
      await tester.tap(find.byTooltip('目录侧边栏'));
      await tester.pumpAndSettle();
      expect(find.text('目录结构'), findsOneWidget);
      expect(find.text('全部笔记'), findsOneWidget);
      expect(find.byType(Drawer), findsOneWidget);

      // Select "Android" folder inside drawer -> closes drawer and enters Android
      await tester.tap(
        find.descendant(
          of: find.byType(Drawer),
          matching: find.text('Android'),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byType(Drawer), findsNothing);
      expect(find.text('Android (1 文件夹 · 1 篇)'), findsOneWidget);

      // Re-open drawer: "Android" ancestors auto-expanded so "Lifecycle" and "Overview" are visible
      await tester.tap(find.byTooltip('目录侧边栏'));
      await tester.pumpAndSettle();
      expect(
        find.descendant(of: find.byType(Drawer), matching: find.text('Lifecycle')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: find.byType(Drawer), matching: find.text('Overview')),
        findsOneWidget,
      );

      // System back closes drawer first instead of popping folder level
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(find.byType(Drawer), findsNothing);
      expect(find.text('Android (1 文件夹 · 1 篇)'), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
