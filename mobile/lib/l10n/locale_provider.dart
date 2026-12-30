import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';
import '../models/sync_config.dart';
import '../services/ai_service.dart';
import '../theme/jiyue_theme.dart';
import 'app_localizations.dart';

enum AppLocaleMode { system, zh, en }

class LocaleProvider extends ChangeNotifier {
  static const _prefKey = 'jiyue_locale_mode';
  AppLocaleMode _mode = AppLocaleMode.system;

  LocaleProvider() {
    _load();
  }

  AppLocaleMode get mode => _mode;

  Locale? get flutterLocale => switch (_mode) {
    AppLocaleMode.system => null,
    AppLocaleMode.zh => const Locale('zh'),
    AppLocaleMode.en => const Locale('en'),
  };

  Future<void> _load() async {
    final prefs = await SharedPreferences.getInstance();
    final saved = prefs.getString(_prefKey);
    if (saved == null) return;
    for (final m in AppLocaleMode.values) {
      if (m.name == saved) {
        _mode = m;
        notifyListeners();
        break;
      }
    }
  }

  Future<void> setMode(AppLocaleMode next) async {
    if (_mode == next) return;
    _mode = next;
    notifyListeners();
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_prefKey, next.name);
  }
}

/// Returns the localized display name for a theme token without editing the generated theme file.
String localizedThemeName(AppLocalizations l10n, JiyueThemeId id) => switch (id) {
  JiyueThemeId.ink => l10n.themeInkName,
  JiyueThemeId.fog => l10n.themeFogName,
  JiyueThemeId.paper => l10n.themePaperName,
  JiyueThemeId.moss => l10n.themeMossName,
  JiyueThemeId.graphite => l10n.themeGraphiteName,
};

/// Returns the localized description for a theme token.
String localizedThemeDescription(AppLocalizations l10n, JiyueThemeId id) => switch (id) {
  JiyueThemeId.ink => l10n.themeInkDesc,
  JiyueThemeId.fog => l10n.themeFogDesc,
  JiyueThemeId.paper => l10n.themePaperDesc,
  JiyueThemeId.moss => l10n.themeMossDesc,
  JiyueThemeId.graphite => l10n.themeGraphiteDesc,
};

/// Returns the localized label for an AI polish style.
String localizedPolishStyleLabel(AppLocalizations l10n, PolishStyle style) =>
    switch (style) {
      PolishStyle.smart => l10n.polishStyleSmart,
      PolishStyle.professional => l10n.polishStyleProfessional,
      PolishStyle.casual => l10n.polishStyleCasual,
      PolishStyle.summarize => l10n.polishStyleSummarize,
    };

/// Returns the localized sync badge label for a vault profile.
String localizedSyncBadgeLabel(AppLocalizations l10n, VaultProfile profile) {
  if (profile.s3Config != null) {
    final bucket = profile.s3Config!.bucket.trim();
    return bucket.isEmpty ? 'S3' : 'S3 · $bucket';
  }
  if (profile.webdavConfig != null) {
    return 'WebDAV';
  }
  return profile.isExternal ? l10n.syncBadgeExternal : l10n.syncBadgeLocal;
}
