import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:mobile/app/core/utils/secure_screen.dart';

class _SecureScreen extends StatefulWidget {
  const _SecureScreen();

  @override
  State<_SecureScreen> createState() => _SecureScreenState();
}

class _SecureScreenState extends State<_SecureScreen> with SecureScreenMixin {
  @override
  Widget build(BuildContext context) => const SizedBox();
}

void main() {
  // The channel `MainActivity.kt` answers on Android.
  const channel = MethodChannel('secure_screen');
  late List<String> calls;

  setUp(() {
    calls = [];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (call) async {
          calls.add(call.method);
          return null;
        });
  });

  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
  });

  testWidgets(
    'on Android a secure screen blocks screenshots while shown',
    variant: TargetPlatformVariant.only(TargetPlatform.android),
    (tester) async {
      await tester.pumpWidget(const _SecureScreen());
      expect(calls, ['enable']);

      await tester.pumpWidget(const SizedBox());
      expect(calls, ['enable', 'disable']);
    },
  );

  testWidgets(
    'elsewhere a secure screen calls no platform code',
    variant: TargetPlatformVariant.only(TargetPlatform.iOS),
    (tester) async {
      await tester.pumpWidget(const _SecureScreen());
      await tester.pumpWidget(const SizedBox());
      expect(calls, isEmpty);
    },
  );
}
