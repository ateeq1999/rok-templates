import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

/// The channel `MainActivity.kt` answers: `enable` sets the window's
/// `FLAG_SECURE`, `disable` clears it.
const _channel = MethodChannel('secure_screen');

/// Mix into a [State] to block screenshots / screen recording while the
/// screen is visible.
///
/// Android: sets `FLAG_SECURE` on the window through `MainActivity.kt`.
/// The flag is cleared in [dispose], so the rest of the app is unaffected.
///
/// iOS: OS-level screenshot prevention requires an app-wide blur overlay
/// on `AppLifecycleState.inactive`. Left as a project-level decision —
/// see [docs/security.md] for the recommended approach.
mixin SecureScreenMixin<T extends StatefulWidget> on State<T> {
  static bool get _onAndroid =>
      !kIsWeb && defaultTargetPlatform == TargetPlatform.android;

  @override
  void initState() {
    super.initState();
    if (_onAndroid) {
      _channel.invokeMethod<void>('enable');
    }
  }

  @override
  void dispose() {
    if (_onAndroid) {
      _channel.invokeMethod<void>('disable');
    }
    super.dispose();
  }
}
