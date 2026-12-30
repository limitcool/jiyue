import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'bridge/vault_service.dart';
import 'l10n/app_localizations.dart';
import 'l10n/locale_provider.dart';
import 'theme/jiyue_theme.dart';
import 'theme/theme_provider.dart';
import 'views/onboarding_page.dart';
import 'views/vault_page.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();

  // 初始化笔记库服务
  final vaultService = VaultService.instance;
  await vaultService.init();

  // 初始化主题与语言提供者
  final themeProvider = ThemeProvider();
  final localeProvider = LocaleProvider();

  runApp(JiyueMobileApp(
    themeProvider: themeProvider,
    localeProvider: localeProvider,
    vaultService: vaultService,
  ));
}

class JiyueMobileApp extends StatefulWidget {
  final ThemeProvider themeProvider;
  final LocaleProvider? localeProvider;
  final VaultService vaultService;

  const JiyueMobileApp({
    super.key,
    required this.themeProvider,
    this.localeProvider,
    required this.vaultService,
  });

  @override
  State<JiyueMobileApp> createState() => _JiyueMobileAppState();
}

class _JiyueMobileAppState extends State<JiyueMobileApp> {
  late final LocaleProvider _localeProvider;
  late final bool _ownsLocaleProvider;

  @override
  void initState() {
    super.initState();
    _ownsLocaleProvider = widget.localeProvider == null;
    _localeProvider = widget.localeProvider ?? LocaleProvider();
    widget.themeProvider.addListener(_onStateChanged);
    _localeProvider.addListener(_onStateChanged);
    widget.vaultService.addListener(_onStateChanged);
  }

  @override
  void dispose() {
    widget.themeProvider.removeListener(_onStateChanged);
    _localeProvider.removeListener(_onStateChanged);
    if (_ownsLocaleProvider) {
      _localeProvider.dispose();
    }
    widget.vaultService.removeListener(_onStateChanged);
    super.dispose();
  }

  void _onStateChanged() {
    setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final colors = widget.themeProvider.colors;

    // 同步设置系统状态栏与底部导航栏颜色
    SystemChrome.setSystemUIOverlayStyle(
      SystemUiOverlayStyle(
        statusBarColor: Colors.transparent,
        statusBarIconBrightness:
            colors.isDark ? Brightness.light : Brightness.dark,
        systemNavigationBarColor: colors.panel,
        systemNavigationBarIconBrightness:
            colors.isDark ? Brightness.light : Brightness.dark,
      ),
    );

    return MaterialApp(
      onGenerateTitle: (context) => AppLocalizations.of(context).appTitle,
      locale: _localeProvider.flutterLocale,
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        brightness: colors.isDark ? Brightness.dark : Brightness.light,
        scaffoldBackgroundColor: colors.canvas,
        dividerColor: colors.borderSubtle,
        fontFamily: 'Noto Sans SC',
        snackBarTheme: SnackBarThemeData(
          backgroundColor: colors.elevated,
          behavior: SnackBarBehavior.floating,
          elevation: 0,
          contentTextStyle: TextStyle(
            color: colors.textPrimary,
            fontSize: JiyueTokens.fontBase,
          ),
          actionTextColor: colors.accent,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(JiyueTokens.radiusMd),
            side: BorderSide(color: colors.border, width: 1),
          ),
        ),
        bottomSheetTheme: BottomSheetThemeData(
          backgroundColor: Colors.transparent,
          modalBarrierColor: colors.scrim,
          elevation: 0,
        ),
        colorScheme: ColorScheme(
          brightness: colors.isDark ? Brightness.dark : Brightness.light,
          primary: colors.accent,
          onPrimary: colors.onAccent,
          secondary: colors.accent,
          onSecondary: colors.onAccent,
          surface: colors.surface,
          onSurface: colors.textPrimary,
          error: colors.danger,
          onError: colors.onAccent,
        ),
      ),
      home: widget.vaultService.hasActiveVault
          ? VaultPage(
              themeProvider: widget.themeProvider,
              localeProvider: _localeProvider,
              vaultService: widget.vaultService,
            )
          : OnboardingPage(
              themeProvider: widget.themeProvider,
              localeProvider: _localeProvider,
              vaultService: widget.vaultService,
            ),
    );
  }
}
