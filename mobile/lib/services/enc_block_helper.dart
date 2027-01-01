import 'dart:io';

/// One ` ```jiyue-enc ` fenced block located inside a Markdown document.
class EncBlockSpan {
  final int index;
  final int start;
  final int end;
  final String rawBlock;

  const EncBlockSpan({
    required this.index,
    required this.start,
    required this.end,
    required this.rawBlock,
  });
}

/// Segment of a Markdown document split into alternating plain Markdown and encrypted blocks.
class MarkdownSegment {
  final String? markdown;
  final EncBlockSpan? encryptedBlock;

  const MarkdownSegment.markdown(this.markdown) : encryptedBlock = null;
  const MarkdownSegment.encrypted(this.encryptedBlock) : markdown = null;

  bool get isEncrypted => encryptedBlock != null;
}

/// Single-source parser for ` ```jiyue-enc ` / `~~~jiyue-enc` fenced blocks in Dart.
class EncBlockHelper {
  EncBlockHelper._();

  static final RegExp _openFenceRe = RegExp(r'^ {0,3}(`{3,}|~{3,})([^\r\n]*)$');

  static bool _isEncInfo(String info) {
    final trimmed = info.trim();
    if (trimmed.isEmpty) return false;
    final first = trimmed.split(RegExp(r'\s+')).first;
    return first.toLowerCase() == 'jiyue-enc';
  }

  /// Finds every `jiyue-enc` fenced block in [markdown] with exact UTF-16 code-unit offsets.
  static List<EncBlockSpan> findEncBlocks(String markdown) {
    final spans = <EncBlockSpan>[];
    final len = markdown.length;
    var offset = 0;
    String? openChar;
    var openLen = 0;
    int? encStart;

    while (offset < len) {
      final nl = markdown.indexOf('\n', offset);
      final lineEnd = nl == -1 ? len : nl + 1;
      var line = markdown.substring(offset, lineEnd);
      if (line.endsWith('\n')) line = line.substring(0, line.length - 1);
      if (line.endsWith('\r')) line = line.substring(0, line.length - 1);

      if (openChar == null) {
        final m = _openFenceRe.firstMatch(line);
        if (m != null) {
          final fence = m.group(1)!;
          final info = m.group(2)!;
          final ch = fence[0];
          // Backtick info strings cannot contain backticks per CommonMark.
          if (!(ch == '`' && info.contains('`'))) {
            openChar = ch;
            openLen = fence.length;
            if (_isEncInfo(info)) {
              encStart = offset;
            }
          }
        }
      } else {
        final trimmedLeft = line.replaceFirst(RegExp(r'^ {0,3}'), '');
        var count = 0;
        while (count < trimmedLeft.length && trimmedLeft[count] == openChar) {
          count++;
        }
        final isClosing =
            count >= openLen && trimmedLeft.substring(count).trim().isEmpty;
        if (isClosing) {
          if (encStart != null) {
            final blockEnd = nl == -1 ? len : nl;
            spans.add(
              EncBlockSpan(
                index: spans.length,
                start: encStart,
                end: blockEnd,
                rawBlock: markdown.substring(encStart, blockEnd),
              ),
            );
            encStart = null;
          }
          openChar = null;
          openLen = 0;
        }
      }
      offset = lineEnd;
    }

    if (encStart != null) {
      spans.add(
        EncBlockSpan(
          index: spans.length,
          start: encStart,
          end: len,
          rawBlock: markdown.substring(encStart, len),
        ),
      );
    }

    return spans;
  }

  /// Splits [markdown] into alternating plain Markdown segments and encrypted block cards.
  static List<MarkdownSegment> splitSegments(String markdown) {
    final blocks = findEncBlocks(markdown);
    if (blocks.isEmpty) {
      return [MarkdownSegment.markdown(markdown)];
    }
    final out = <MarkdownSegment>[];
    var cursor = 0;
    for (final b in blocks) {
      if (b.start > cursor) {
        final plain = markdown.substring(cursor, b.start);
        if (plain.trim().isNotEmpty) {
          out.add(MarkdownSegment.markdown(plain));
        }
      }
      out.add(MarkdownSegment.encrypted(b));
      cursor = b.end;
    }
    if (cursor < markdown.length) {
      final tail = markdown.substring(cursor);
      if (tail.trim().isNotEmpty) {
        out.add(MarkdownSegment.markdown(tail));
      }
    }
    return out;
  }

  /// Replaces [span] in [markdown] with [replacement].
  static String replaceSpan(
    String markdown,
    EncBlockSpan span,
    String replacement,
  ) {
    return markdown.substring(0, span.start) +
        replacement +
        markdown.substring(span.end);
  }

  /// Strips all `jiyue-enc` blocks so list previews and search never leak ciphertext.
  static String stripEncBlocks(String markdown) {
    final blocks = findEncBlocks(markdown);
    if (blocks.isEmpty) return markdown;
    final buf = StringBuffer();
    var cursor = 0;
    for (final b in blocks) {
      if (b.start > cursor) {
        buf.write(markdown.substring(cursor, b.start));
      }
      cursor = b.end;
    }
    if (cursor < markdown.length) {
      buf.write(markdown.substring(cursor));
    }
    return buf.toString();
  }

  /// Validates and parses a desktop LAN one-time QR unlock URL (`http://<lan-ip>:<port>/unlock?t=<token>`).
  /// Rejects public internet hosts to prevent accidental token/POST submission outside the LAN.
  static Uri? parseLanUnlockUrl(String raw) {
    final uri = Uri.tryParse(raw.trim());
    if (uri == null) return null;
    if (uri.scheme != 'http' || uri.path != '/unlock' || uri.port <= 0) {
      return null;
    }
    final token = uri.queryParameters['t'] ?? '';
    if (token.length < 8) return null;
    if (!_isPrivateOrLoopbackHost(uri.host)) return null;
    return uri;
  }

  static bool _isPrivateOrLoopbackHost(String host) {
    if (host == 'localhost' || host == '127.0.0.1' || host == '::1') {
      return true;
    }
    final parsed = InternetAddress.tryParse(host);
    if (parsed == null) return false;
    if (parsed.type == InternetAddressType.IPv4) {
      final b = parsed.rawAddress;
      if (b.length != 4) return false;
      // 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 127.0.0.0/8, 169.254.0.0/16, 100.64.0.0/10
      return b[0] == 10 ||
          b[0] == 127 ||
          (b[0] == 172 && b[1] >= 16 && b[1] <= 31) ||
          (b[0] == 192 && b[1] == 168) ||
          (b[0] == 169 && b[1] == 254) ||
          (b[0] == 100 && b[1] >= 64 && b[1] <= 127);
    }
    return parsed.isLoopback || parsed.isLinkLocal;
  }
}
