import 'dart:convert';
import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jiyue_mobile/l10n/app_localizations.dart';
import 'package:jiyue_mobile/l10n/locale_provider.dart';
import 'package:jiyue_mobile/theme/jiyue_theme.dart';
import 'package:jiyue_mobile/widgets/bottom_bar.dart';
import 'package:jiyue_mobile/widgets/daily_card.dart';
import 'package:shared_preferences/shared_preferences.dart';

Directory _resolveMobileRoot() {
  final cwd = Directory.current;
  if (File('${cwd.path}${Platform.pathSeparator}pubspec.yaml').existsSync()) {
    return cwd;
  }
  final nested = Directory('${cwd.path}${Platform.pathSeparator}mobile');
  if (File('${nested.path}${Platform.pathSeparator}pubspec.yaml')
      .existsSync()) {
    return nested;
  }
  throw StateError('Cannot locate mobile root from ${cwd.path}');
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('app_zh.arb and app_en.arb have identical message keys', () {
    final root = _resolveMobileRoot();
    final zhMap =
        jsonDecode(
              File('${root.path}/lib/l10n/app_zh.arb').readAsStringSync(),
            )
            as Map<String, dynamic>;
    final enMap =
        jsonDecode(
              File('${root.path}/lib/l10n/app_en.arb').readAsStringSync(),
            )
            as Map<String, dynamic>;

    final zhKeys = zhMap.keys.where((k) => !k.startsWith('@')).toSet();
    final enKeys = enMap.keys.where((k) => !k.startsWith('@')).toSet();

    expect(
      enKeys.difference(zhKeys),
      isEmpty,
      reason: 'Extra keys in app_en.arb not in app_zh.arb',
    );
    expect(
      zhKeys.difference(enKeys),
      isEmpty,
      reason: 'Missing keys in app_en.arb from app_zh.arb',
    );
  });

  test('LocaleProvider persists locale mode across restarts', () async {
    SharedPreferences.setMockInitialValues({});
    final p1 = LocaleProvider();
    expect(p1.mode, AppLocaleMode.system);
    expect(p1.flutterLocale, isNull);

    await p1.setMode(AppLocaleMode.en);
    expect(p1.flutterLocale, const Locale('en'));

    final p2 = LocaleProvider();
    await Future<void>.delayed(Duration.zero);
    expect(p2.mode, AppLocaleMode.en);
    expect(p2.flutterLocale, const Locale('en'));
  });

  testWidgets('Bottom bar and DailyHeroCard render English and Chinese locales',
      (tester) async {
    for (final (locale, expectVault, expectInbox, expectSettings) in [
      (const Locale('zh'), '笔记库', '速记', '设置'),
      (const Locale('en'), 'Vault', 'Inbox', 'Settings'),
    ]) {
      await tester.pumpWidget(
        MaterialApp(
          locale: locale,
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: Scaffold(
            body: DailyHeroCard(
              colors: JiyueThemeColors.ink,
              onTapRecord: () {},
            ),
            bottomNavigationBar: JiyueBottomBar(
              currentIndex: 0,
              colors: JiyueThemeColors.ink,
              onTabSelected: (_) {},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text(expectVault), findsOneWidget);
      expect(find.text(expectInbox), findsWidgets);
      expect(find.text(expectSettings), findsOneWidget);
    }
  });
}
