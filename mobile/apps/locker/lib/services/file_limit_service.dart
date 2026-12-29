import "package:dio/dio.dart";
import "package:ente_accounts/models/user_details.dart";
import "package:locker/services/configuration.dart";
import "package:logging/logging.dart";
import "package:shared_preferences/shared_preferences.dart";

/// Keeps the file limit that the server reports for the account.
class FileLimitService {
  static const _serverFileLimitKey = "locker_server_file_limit";

  FileLimitService._privateConstructor();

  static final FileLimitService instance =
      FileLimitService._privateConstructor();

  final _logger = Logger("FileLimitService");

  SharedPreferences? _preferences;
  late Dio _enteDio;

  void init(SharedPreferences preferences, Dio enteDio) {
    _preferences = preferences;
    _enteDio = enteDio;
  }

  /// The server limit if known, otherwise the limit built into the app.
  int getFileLimit(UserDetails? userDetails) {
    final serverLimit = _preferences?.getInt(_serverFileLimitKey);
    if (serverLimit != null) {
      return serverLimit;
    }
    final appLimit = userDetails?.getLockerFileLimit() ?? 100;
    if (!Configuration.instance.isEnteProduction() && appLimit < 1000) {
      return 1000;
    }
    return appLimit;
  }

  /// Keeps the last known limit if the request fails.
  Future<void> refresh() async {
    final preferences = _preferences;
    final token = Configuration.instance.getToken();
    if (preferences == null || token == null) {
      return;
    }
    try {
      final response = await _enteDio.get("/users/locker-usage");
      // Do not store the limit of an account that logged out meanwhile.
      if (Configuration.instance.getToken() != token) {
        return;
      }
      final Object? limit = response.data["fileLimit"];
      if (limit is int && limit > 0) {
        await preferences.setInt(_serverFileLimitKey, limit);
      } else {
        await preferences.remove(_serverFileLimitKey);
      }
    } catch (e, s) {
      _logger.warning("Failed to fetch file limit", e, s);
    }
  }
}
