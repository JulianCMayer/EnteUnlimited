import "dart:convert";
import "dart:io";
import "dart:typed_data";

import "package:dio/dio.dart";
import "package:ente_accounts/models/user_details.dart";
import "package:flutter_test/flutter_test.dart";
import "package:locker/services/configuration.dart";
import "package:locker/services/file_limit_service.dart";
import "package:shared_preferences/shared_preferences.dart";

import "../test_utils/configuration_test_util.dart";

class _FakeAdapter implements HttpClientAdapter {
  int statusCode = 200;
  Object body = <String, Object>{};
  Future<void> Function()? beforeResponse;

  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<Uint8List>? requestStream,
    Future<void>? cancelFuture,
  ) async {
    expect(options.path, "/users/locker-usage");
    await beforeResponse?.call();
    return ResponseBody.fromString(
      jsonEncode(body),
      statusCode,
      headers: {
        Headers.contentTypeHeader: [Headers.jsonContentType],
      },
    );
  }

  @override
  void close({bool force = false}) {}
}

void main() {
  final service = FileLimitService.instance;
  final userDetails = UserDetails.fromMap({
    "email": "test@example.org",
    "usage": 0,
    "subscription": {
      "productID": "free",
      "storage": 0,
      "originalTransactionID": "",
      "paymentProvider": "",
      "expiryTime": 0,
      "price": "",
      "period": "",
    },
  });
  late _FakeAdapter adapter;
  late Directory root;

  setUp(() async {
    root = await setupLockerConfigurationForTest("file_limit");
    await Configuration.instance.setHttpEndpoint("https://example.org");
    await Configuration.instance.setToken("token");
    adapter = _FakeAdapter();
    service.init(
      await SharedPreferences.getInstance(),
      Dio()..httpClientAdapter = adapter,
    );
  });

  tearDown(() async {
    clearLockerConfigurationTestHandlers();
    await root.delete(recursive: true);
  });

  test("uses the app limit until the server limit is known", () {
    expect(service.getFileLimit(userDetails), 1000);
    expect(service.getFileLimit(null), 1000);
  });

  test("keeps the app limits of ente.com", () async {
    await Configuration.instance.setHttpEndpoint("https://api.ente.com");

    expect(service.getFileLimit(userDetails), 100);
  });

  test("uses and remembers the server limit", () async {
    adapter.body = {"fileLimit": 1000000};
    await service.refresh();

    expect(service.getFileLimit(userDetails), 1000000);
  });

  test("uses a server limit below the app limit", () async {
    adapter.body = {"fileLimit": 500};
    await service.refresh();

    expect(service.getFileLimit(userDetails), 500);
  });

  test("keeps the last server limit when the request fails", () async {
    adapter.body = {"fileLimit": 5000};
    await service.refresh();

    adapter.statusCode = 500;
    await service.refresh();

    expect(service.getFileLimit(userDetails), 5000);
  });

  test("drops the server limit when the response lacks it", () async {
    adapter.body = {"fileLimit": 5000};
    await service.refresh();

    adapter.body = <String, Object>{};
    await service.refresh();

    expect(service.getFileLimit(userDetails), 1000);
  });

  test("ignores a response that arrives after logout", () async {
    adapter.body = {"fileLimit": 5000};
    adapter.beforeResponse = Configuration.instance.logout;
    await service.refresh();

    await Configuration.instance.setHttpEndpoint("https://example.org");
    expect(service.getFileLimit(userDetails), 1000);
  });
}
