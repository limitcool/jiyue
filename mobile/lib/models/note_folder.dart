import 'note.dart';

/// Represents a direct subfolder under the currently browsed folder.
class FolderEntry {
  final String path;
  final String name;
  final int noteCount;

  const FolderEntry({
    required this.path,
    required this.name,
    required this.noteCount,
  });
}

/// Immediate contents of a folder: direct child subfolders and direct notes.
class FolderListing {
  final List<FolderEntry> subfolders;
  final List<NoteSummary> directNotes;

  const FolderListing({
    required this.subfolders,
    required this.directNotes,
  });

  bool get isEmpty => subfolders.isEmpty && directNotes.isEmpty;
}

/// Splits a vault-relative path using `/` or `\` and drops empty / `.` segments.
List<String> _splitCleanSegments(String rawPath) {
  return rawPath
      .split(RegExp(r'[/\\]'))
      .where((seg) => seg.isNotEmpty && seg != '.')
      .toList();
}

/// Normalized folder path of a note (empty string for root-level notes).
String noteFolderOf(String notePath) {
  final parts = _splitCleanSegments(notePath);
  if (parts.length <= 1) return '';
  return parts.sublist(0, parts.length - 1).join('/');
}

/// Normalized folder segments for a folder path (empty list for root).
List<String> folderSegmentsOf(String folderPath) {
  return _splitCleanSegments(folderPath);
}

/// Parent folder path for a folder path (empty string for root or top-level).
String parentFolderOf(String folderPath) {
  final parts = folderSegmentsOf(folderPath);
  if (parts.length <= 1) return '';
  return parts.sublist(0, parts.length - 1).join('/');
}

/// True when at least one note resides inside a subfolder.
bool hasAnyFolders(Iterable<NoteSummary> notes) {
  return notes.any((n) => noteFolderOf(n.path).isNotEmpty);
}

/// Builds direct subfolders (with recursive note counts) and direct notes
/// under [currentFolder].
FolderListing buildFolderListing(
  List<NoteSummary> notes,
  String currentFolder,
) {
  final curSegs = folderSegmentsOf(currentFolder);
  final counts = <String, int>{};
  final names = <String, String>{};
  final directNotes = <NoteSummary>[];

  for (final note in notes) {
    final noteSegs = folderSegmentsOf(noteFolderOf(note.path));
    if (noteSegs.length < curSegs.length) continue;

    var matchesPrefix = true;
    for (var i = 0; i < curSegs.length; i++) {
      if (noteSegs[i] != curSegs[i]) {
        matchesPrefix = false;
        break;
      }
    }
    if (!matchesPrefix) continue;

    if (noteSegs.length == curSegs.length) {
      directNotes.add(note);
    } else {
      final childName = noteSegs[curSegs.length];
      final childPath = [...curSegs, childName].join('/');
      names[childPath] = childName;
      counts[childPath] = (counts[childPath] ?? 0) + 1;
    }
  }

  final subfolders = counts.entries
      .map(
        (e) => FolderEntry(
          path: e.key,
          name: names[e.key]!,
          noteCount: e.value,
        ),
      )
      .toList()
    ..sort((a, b) {
      final cmp = a.name.toLowerCase().compareTo(b.name.toLowerCase());
      return cmp != 0 ? cmp : a.name.compareTo(b.name);
    });

  return FolderListing(
    subfolders: subfolders,
    directNotes: directNotes,
  );
}
