import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:jiyue_mobile/l10n/app_localizations.dart';
import 'package:jiyue_mobile/services/enc_block_helper.dart';
import 'package:jiyue_mobile/theme/jiyue_theme.dart';
import 'package:jiyue_mobile/widgets/jiyue_controls.dart';

void main() {
  group('EncBlockHelper parser & LAN unlock validator', () {
    const sampleBlock = '```jiyue-enc\nversion: 1\nsalt: abc\nnonce: def\ndata: xyz\n```';

    test('findEncBlocks and splitSegments locate multiple blocks cleanly', () {
      const md = '# Title\n\nBefore\n\n$sampleBlock\n\nMiddle\n\n$sampleBlock\n\nAfter';
      final blocks = EncBlockHelper.findEncBlocks(md);
      expect(blocks.length, 2);
      expect(blocks[0].rawBlock, sampleBlock);
      expect(blocks[1].rawBlock, sampleBlock);

      final segments = EncBlockHelper.splitSegments(md);
      expect(segments.where((s) => s.isEncrypted).length, 2);
      expect(segments.where((s) => !s.isEncrypted).length, 3);
    });

    test('stripEncBlocks removes ciphertext from previews while preserving plain text', () {
      const md = 'Visible summary\n\n$sampleBlock\n\nTrailing line';
      final stripped = EncBlockHelper.stripEncBlocks(md);
      expect(stripped.contains('Visible summary'), isTrue);
      expect(stripped.contains('Trailing line'), isTrue);
      expect(stripped.contains('jiyue-enc'), isFalse);
      expect(stripped.contains('salt:'), isFalse);
    });

    test('replaceSpan replaces only the targeted encrypted block', () {
      const md = 'A\n\n$sampleBlock\n\nB';
      final span = EncBlockHelper.findEncBlocks(md).single;
      final out = EncBlockHelper.replaceSpan(md, span, 'Plaintext restored');
      expect(out, 'A\n\nPlaintext restored\n\nB');
    });

    test('parseLanUnlockUrl accepts private LAN URLs and rejects public hosts', () {
      expect(
        EncBlockHelper.parseLanUnlockUrl(
          'http://192.168.1.23:54321/unlock?t=abcdef1234567890',
        ),
        isNotNull,
      );
      expect(
        EncBlockHelper.parseLanUnlockUrl(
          'http://10.0.0.5:8080/unlock?t=abcdef1234567890',
        ),
        isNotNull,
      );
      expect(
        EncBlockHelper.parseLanUnlockUrl(
          'http://127.0.0.1:8080/unlock?t=abcdef1234567890',
        ),
        isNotNull,
      );
      // Reject public domain, wrong path, short token, or HTTPS
      expect(
        EncBlockHelper.parseLanUnlockUrl(
          'http://evil.example.com:8080/unlock?t=abcdef1234567890',
        ),
        isNull,
      );
      expect(
        EncBlockHelper.parseLanUnlockUrl(
          'http://192.168.1.23:54321/other?t=abcdef1234567890',
        ),
        isNull,
      );
      expect(
        EncBlockHelper.parseLanUnlockUrl(
          'http://192.168.1.23:54321/unlock?t=short',
        ),
        isNull,
      );
    });
  });

  group('Mobile Encrypted Card & Status Banner Widget Tests', () {
    testWidgets('JiyueEncryptedBlockCard & JiyueStatusBanner render in Paper and Ink',
        (tester) async {
      for (final colors in [JiyueThemeColors.paper, JiyueThemeColors.ink]) {
        var tapped = false;
        await tester.pumpWidget(
          MaterialApp(
            locale: const Locale('zh'),
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            home: Scaffold(
              backgroundColor: colors.canvas,
              body: Padding(
                padding: const EdgeInsets.all(16),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    JiyueStatusBanner(
                      colors: colors,
                      icon: 'shield',
                      title: '当前笔记库',
                      subtitle: '已就绪',
                      tone: JiyueBadgeTone.ok,
                    ),
                    JiyueEncryptedBlockCard(
                      colors: colors,
                      title: '已加密内容块',
                      subtitle: 'Argon2id + XChaCha20 · 点击解锁查看或编辑',
                      actionLabel: '解锁查看',
                      onUnlock: () => tapped = true,
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        expect(find.text('已加密内容块'), findsOneWidget);
        expect(find.text('解锁查看'), findsOneWidget);
        await tester.tap(find.text('解锁查看'));
        await tester.pump();
        expect(tapped, isTrue);
      }
    });
  });
}
