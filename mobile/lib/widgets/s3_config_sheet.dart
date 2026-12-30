import 'package:flutter/material.dart';
import '../bridge/vault_service.dart';
import '../l10n/app_localizations.dart';
import '../models/sync_config.dart';
import '../theme/jiyue_theme.dart';
import 'jiyue_controls.dart';

class S3ConfigSheet extends StatefulWidget {
  final VaultService vaultService;
  final JiyueThemeColors colors;

  const S3ConfigSheet({
    super.key,
    required this.vaultService,
    required this.colors,
  });

  static Future<void> show(
    BuildContext context, {
    required VaultService vaultService,
    required JiyueThemeColors colors,
  }) {
    return showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) => S3ConfigSheet(
        vaultService: vaultService,
        colors: colors,
      ),
    );
  }

  @override
  State<S3ConfigSheet> createState() => _S3ConfigSheetState();
}

class _S3ConfigSheetState extends State<S3ConfigSheet> {
  // 0 = S3, 1 = WebDAV
  late int _backendIndex;

  // S3 fields
  late final TextEditingController _endpointCtrl;
  late final TextEditingController _bucketCtrl;
  late final TextEditingController _regionCtrl;
  late final TextEditingController _accessKeyCtrl;
  late final TextEditingController _secretKeyCtrl;
  late final TextEditingController _prefixCtrl;
  late bool _forcePathStyle;

  // WebDAV fields
  late final TextEditingController _davEndpointCtrl;
  late final TextEditingController _davUserCtrl;
  late final TextEditingController _davPassCtrl;
  late final TextEditingController _davRootCtrl;

  // Shared optional E2EE passphrase
  late final TextEditingController _e2eeCtrl;

  bool _testing = false;
  JiyueBadgeTone? _testTone;
  String? _testMessage;

  @override
  void initState() {
    super.initState();
    final s3 = widget.vaultService.s3Config;
    final dav = widget.vaultService.webdavConfig;
    _backendIndex = (s3 == null && dav != null) ? 1 : 0;

    _endpointCtrl = TextEditingController(text: s3?.endpoint ?? '');
    _bucketCtrl = TextEditingController(text: s3?.bucket ?? '');
    _regionCtrl = TextEditingController(text: s3?.region ?? 'us-east-1');
    _accessKeyCtrl = TextEditingController(text: s3?.accessKeyId ?? '');
    _secretKeyCtrl = TextEditingController(text: s3?.secretAccessKey ?? '');
    _prefixCtrl = TextEditingController(
      text: s3?.rootPrefix ?? 'jiyue/${widget.vaultService.vaultName}/',
    );
    _forcePathStyle = s3?.forcePathStyle ?? true;

    _davEndpointCtrl = TextEditingController(text: dav?.endpoint ?? '');
    _davUserCtrl = TextEditingController(text: dav?.username ?? '');
    _davPassCtrl = TextEditingController(text: dav?.password ?? '');
    _davRootCtrl = TextEditingController(
      text: dav?.root ?? 'jiyue/${widget.vaultService.vaultName}/',
    );
    final existingPassphrase = (s3?.e2eePassphrase.trim().isNotEmpty ?? false)
        ? s3!.e2eePassphrase
        : (dav?.e2eePassphrase ?? '');
    _e2eeCtrl = TextEditingController(text: existingPassphrase);
  }

  @override
  void dispose() {
    _endpointCtrl.dispose();
    _bucketCtrl.dispose();
    _regionCtrl.dispose();
    _accessKeyCtrl.dispose();
    _secretKeyCtrl.dispose();
    _prefixCtrl.dispose();
    _davEndpointCtrl.dispose();
    _davUserCtrl.dispose();
    _davPassCtrl.dispose();
    _davRootCtrl.dispose();
    _e2eeCtrl.dispose();
    super.dispose();
  }

  S3Config? _buildS3Config() {
    final endpoint = _endpointCtrl.text.trim();
    final bucket = _bucketCtrl.text.trim();
    if (endpoint.isEmpty || bucket.isEmpty) return null;
    return S3Config(
      endpoint: endpoint,
      region: _regionCtrl.text.trim().isEmpty
          ? 'us-east-1'
          : _regionCtrl.text.trim(),
      bucket: bucket,
      accessKeyId: _accessKeyCtrl.text.trim(),
      secretAccessKey: _secretKeyCtrl.text.trim(),
      rootPrefix: _prefixCtrl.text.trim(),
      forcePathStyle: _forcePathStyle,
      e2eePassphrase: _e2eeCtrl.text.trim(),
    );
  }

  WebDavConfig? _buildWebDavConfig() {
    final endpoint = _davEndpointCtrl.text.trim();
    if (endpoint.isEmpty) return null;
    return WebDavConfig(
      endpoint: endpoint,
      username: _davUserCtrl.text.trim(),
      password: _davPassCtrl.text,
      root: _davRootCtrl.text.trim(),
      e2eePassphrase: _e2eeCtrl.text.trim(),
    );
  }

  Future<void> _testConnection() async {
    final l10n = AppLocalizations.of(context);
    final Map<String, dynamic>? storeJson;
    if (_backendIndex == 0) {
      storeJson = _buildS3Config()?.toJson();
      if (storeJson == null) {
        setState(() {
          _testTone = JiyueBadgeTone.warn;
          _testMessage = l10n.s3NeedFields;
        });
        return;
      }
    } else {
      storeJson = _buildWebDavConfig()?.toJson();
      if (storeJson == null) {
        setState(() {
          _testTone = JiyueBadgeTone.warn;
          _testMessage = l10n.s3NeedDavEndpoint;
        });
        return;
      }
    }

    setState(() {
      _testing = true;
      _testTone = JiyueBadgeTone.neutral;
      _testMessage = l10n.s3TestingMsg;
    });

    final result = await widget.vaultService.testSyncConnection(storeJson);
    if (!mounted) return;
    setState(() {
      _testing = false;
      _testTone = result.success ? JiyueBadgeTone.ok : JiyueBadgeTone.danger;
      _testMessage = result.message.isNotEmpty
          ? result.message
          : (result.success ? l10n.s3TestOk : l10n.s3TestFailed);
    });
  }

  Future<void> _saveConfig() async {
    final l10n = AppLocalizations.of(context);
    if (_backendIndex == 0) {
      final cfg = _buildS3Config();
      if (cfg == null) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.s3SaveMissing)),
        );
        return;
      }
      await widget.vaultService.saveS3Config(cfg);
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.s3SaveDone)),
        );
        Navigator.of(context).pop();
      }
    } else {
      final cfg = _buildWebDavConfig();
      if (cfg == null) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.s3DavSaveMissing)),
        );
        return;
      }
      await widget.vaultService.saveWebDavConfig(cfg);
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(l10n.s3DavSaveDone)),
        );
        Navigator.of(context).pop();
      }
    }
  }

  Future<void> _unbindSync() async {
    final l10n = AppLocalizations.of(context);
    await widget.vaultService.clearSyncConfig();
    if (mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(l10n.s3UnbindDone)),
      );
      Navigator.of(context).pop();
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    final colors = widget.colors;
    final hasRemoteSync = widget.vaultService.activeVault?.hasRemoteSync ?? false;

    return JiyueModalSheet(
      colors: colors,
      icon: 'link',
      title: l10n.s3Title,
      subtitle: l10n.s3Subtitle(widget.vaultService.vaultName),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          JiyueSegmented(
            colors: colors,
            fullWidth: true,
            selectedIndex: _backendIndex,
            items: [
              (l10n.s3TabS3, 'link'),
              ('WebDAV', 'folder'),
            ],
            onChanged: (idx) {
              setState(() {
                _backendIndex = idx;
                _testTone = null;
                _testMessage = null;
              });
            },
          ),
          const SizedBox(height: 14),

          if (_backendIndex == 0) ...[
            JiyueTextField(
              colors: colors,
              controller: _endpointCtrl,
              label: l10n.s3EndpointLabel,
              hintText: l10n.s3EndpointHint,
            ),
            const SizedBox(height: 12),
            Row(
              children: [
                Expanded(
                  flex: 2,
                  child: JiyueTextField(
                    colors: colors,
                    controller: _bucketCtrl,
                    label: l10n.s3BucketLabel,
                    hintText: l10n.s3BucketHint,
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  flex: 1,
                  child: JiyueTextField(
                    colors: colors,
                    controller: _regionCtrl,
                    label: l10n.s3RegionLabel,
                    hintText: 'us-east-1',
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            JiyueTextField(
              colors: colors,
              controller: _accessKeyCtrl,
              label: l10n.s3AccessKeyLabel,
              hintText: l10n.s3AccessKeyHint,
            ),
            const SizedBox(height: 12),
            JiyueTextField(
              colors: colors,
              controller: _secretKeyCtrl,
              obscureText: true,
              label: l10n.s3SecretKeyLabel,
              hintText: l10n.s3SecretKeyHint,
            ),
            const SizedBox(height: 12),
            JiyueTextField(
              colors: colors,
              controller: _prefixCtrl,
              label: l10n.s3PrefixLabel,
              hintText: l10n.s3PrefixHint,
            ),
            const SizedBox(height: 12),
            JiyueSectionCard(
              colors: colors,
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              child: JiyueSwitchRow(
                colors: colors,
                title: l10n.s3PathStyleTitle,
                subtitle: l10n.s3PathStyleSubtitle,
                value: _forcePathStyle,
                onChanged: (v) => setState(() => _forcePathStyle = v),
              ),
            ),
          ] else ...[
            JiyueTextField(
              colors: colors,
              controller: _davEndpointCtrl,
              label: l10n.s3DavEndpointLabel,
              hintText: l10n.s3DavEndpointHint,
            ),
            const SizedBox(height: 12),
            JiyueTextField(
              colors: colors,
              controller: _davUserCtrl,
              label: l10n.s3DavUserLabel,
              hintText: l10n.s3DavUserHint,
            ),
            const SizedBox(height: 12),
            JiyueTextField(
              colors: colors,
              controller: _davPassCtrl,
              obscureText: true,
              label: l10n.s3DavPassLabel,
              hintText: l10n.s3DavPassHint,
            ),
            const SizedBox(height: 12),
            JiyueTextField(
              colors: colors,
              controller: _davRootCtrl,
              label: l10n.s3DavRootLabel,
              hintText: l10n.s3DavRootHint,
            ),
          ],

          const SizedBox(height: 12),
          JiyueTextField(
            colors: colors,
            controller: _e2eeCtrl,
            obscureText: true,
            label: l10n.s3E2eeLabel,
            hintText: l10n.s3E2eeHint,
          ),

          const SizedBox(height: 12),
          if (_testMessage != null && _testTone != null) ...[
            JiyueBanner(
              colors: colors,
              tone: _testTone!,
              message: _testMessage!,
            ),
            const SizedBox(height: 10),
          ],
          Row(
            children: [
              Expanded(
                child: JiyueButton(
                  colors: colors,
                  label: _testing ? l10n.s3TestingBtn : l10n.s3TestBtn,
                  icon: 'bolt',
                  loading: _testing,
                  kind: JiyueButtonKind.secondary,
                  expand: true,
                  onPressed: _testing ? null : _testConnection,
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: JiyueButton(
                  colors: colors,
                  label: l10n.commonSaveConfig,
                  icon: 'check',
                  kind: JiyueButtonKind.primary,
                  expand: true,
                  onPressed: _saveConfig,
                ),
              ),
            ],
          ),
          if (hasRemoteSync) ...[
            const SizedBox(height: 10),
            JiyueButton(
              colors: colors,
              label: l10n.s3UnbindBtn,
              icon: 'trash',
              kind: JiyueButtonKind.danger,
              size: JiyueControlSize.sm,
              expand: true,
              onPressed: _unbindSync,
            ),
          ],
        ],
      ),
    );
  }
}
