//! Chromium's network errors as `WebEngineLoadingInfo` says them: the
//! code, its name (`net::ERR_FILE_NOT_FOUND`) and the domain it is of.
//!
//! The names are those of Chromium's `net_error_list.h`, as CEF ships it
//! (`include/base/internal/cef_net_error_list.h`).

/// The name of network error `code`, with its `net::` prefix.
pub(crate) fn name(code: i32) -> String {
    let bare = NAMES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("ERR_FAILED", |(_, n)| n);
    format!("net::{bare}")
}

/// The code of the network error called `name` (`net::ERR_…`), as a
/// system's web view that names its errors says it.
#[cfg_attr(not(any(test, web_system)), allow(dead_code))]
pub(crate) fn code_of(name: &str) -> Option<i32> {
    let bare = name.trim().strip_prefix("net::")?;
    NAMES.iter().find(|(_, n)| *n == bare).map(|(c, _)| *c)
}

/// The code of a request of `url` that failed for `reason`, as Chromium's
/// DevTools name it (`Network.ErrorReason`). They have names for the most
/// common errors only; `None` for one it is not told apart by.
#[cfg(any(test, web_cef))]
pub(crate) fn code_of_reason(reason: &str, url: &str) -> Option<i32> {
    Some(match reason {
        "TimedOut" => -7,
        "AccessDenied" => -10,
        "BlockedByClient" => -20,
        "BlockedByResponse" => -27,
        "ConnectionClosed" => -100,
        "ConnectionReset" => -101,
        "ConnectionRefused" => -102,
        "ConnectionAborted" => -103,
        "ConnectionFailed" => -104,
        "NameNotResolved" => -105,
        "InternetDisconnected" => -106,
        "AddressUnreachable" => -109,
        // `Failed`, which a file that is not there is among.
        _ => {
            // `to_file_path` takes an address of any scheme.
            let url = url::Url::parse(url).ok().filter(|u| u.scheme() == "file")?;
            let file = url.to_file_path().ok()?;
            return (!file.exists()).then_some(-6);
        }
    })
}

/// The `WebEngineLoadingInfo.ErrorDomain` of network error `code`, by the
/// range Chromium keeps it in.
pub(crate) fn domain(code: i32) -> i32 {
    match -code {
        100..=199 => 2,
        200..=299 => 3,
        300..=399 => 4,
        600..=699 => 5,
        800..=899 => 6,
        _ => 1,
    }
}

const NAMES: &[(i32, &str)] = &[
    (-1, "ERR_IO_PENDING"),
    (-2, "ERR_FAILED"),
    (-3, "ERR_ABORTED"),
    (-4, "ERR_INVALID_ARGUMENT"),
    (-5, "ERR_INVALID_HANDLE"),
    (-6, "ERR_FILE_NOT_FOUND"),
    (-7, "ERR_TIMED_OUT"),
    (-8, "ERR_FILE_TOO_BIG"),
    (-9, "ERR_UNEXPECTED"),
    (-10, "ERR_ACCESS_DENIED"),
    (-11, "ERR_NOT_IMPLEMENTED"),
    (-12, "ERR_INSUFFICIENT_RESOURCES"),
    (-13, "ERR_OUT_OF_MEMORY"),
    (-14, "ERR_UPLOAD_FILE_CHANGED"),
    (-15, "ERR_SOCKET_NOT_CONNECTED"),
    (-16, "ERR_FILE_EXISTS"),
    (-17, "ERR_FILE_PATH_TOO_LONG"),
    (-18, "ERR_FILE_NO_SPACE"),
    (-19, "ERR_FILE_VIRUS_INFECTED"),
    (-20, "ERR_BLOCKED_BY_CLIENT"),
    (-21, "ERR_NETWORK_CHANGED"),
    (-22, "ERR_BLOCKED_BY_ADMINISTRATOR"),
    (-23, "ERR_SOCKET_IS_CONNECTED"),
    (-25, "ERR_UPLOAD_STREAM_REWIND_NOT_SUPPORTED"),
    (-26, "ERR_CONTEXT_SHUT_DOWN"),
    (-27, "ERR_BLOCKED_BY_RESPONSE"),
    (-29, "ERR_CLEARTEXT_NOT_PERMITTED"),
    (-30, "ERR_BLOCKED_BY_CSP"),
    (-32, "ERR_H2_OR_QUIC_REQUIRED"),
    (-33, "ERR_BLOCKED_BY_ORB"),
    (-100, "ERR_CONNECTION_CLOSED"),
    (-101, "ERR_CONNECTION_RESET"),
    (-102, "ERR_CONNECTION_REFUSED"),
    (-103, "ERR_CONNECTION_ABORTED"),
    (-104, "ERR_CONNECTION_FAILED"),
    (-105, "ERR_NAME_NOT_RESOLVED"),
    (-106, "ERR_INTERNET_DISCONNECTED"),
    (-107, "ERR_SSL_PROTOCOL_ERROR"),
    (-108, "ERR_ADDRESS_INVALID"),
    (-109, "ERR_ADDRESS_UNREACHABLE"),
    (-110, "ERR_SSL_CLIENT_AUTH_CERT_NEEDED"),
    (-111, "ERR_TUNNEL_CONNECTION_FAILED"),
    (-112, "ERR_NO_SSL_VERSIONS_ENABLED"),
    (-113, "ERR_SSL_VERSION_OR_CIPHER_MISMATCH"),
    (-114, "ERR_SSL_RENEGOTIATION_REQUESTED"),
    (-115, "ERR_PROXY_AUTH_UNSUPPORTED"),
    (-117, "ERR_BAD_SSL_CLIENT_AUTH_CERT"),
    (-118, "ERR_CONNECTION_TIMED_OUT"),
    (-119, "ERR_HOST_RESOLVER_QUEUE_TOO_LARGE"),
    (-120, "ERR_SOCKS_CONNECTION_FAILED"),
    (-121, "ERR_SOCKS_CONNECTION_HOST_UNREACHABLE"),
    (-122, "ERR_ALPN_NEGOTIATION_FAILED"),
    (-123, "ERR_SSL_NO_RENEGOTIATION"),
    (-124, "ERR_WINSOCK_UNEXPECTED_WRITTEN_BYTES"),
    (-125, "ERR_SSL_DECOMPRESSION_FAILURE_ALERT"),
    (-126, "ERR_SSL_BAD_RECORD_MAC_ALERT"),
    (-127, "ERR_PROXY_AUTH_REQUESTED"),
    (-130, "ERR_PROXY_CONNECTION_FAILED"),
    (-131, "ERR_MANDATORY_PROXY_CONFIGURATION_FAILED"),
    (-133, "ERR_PRECONNECT_MAX_SOCKET_LIMIT"),
    (-134, "ERR_SSL_CLIENT_AUTH_PRIVATE_KEY_ACCESS_DENIED"),
    (-135, "ERR_SSL_CLIENT_AUTH_CERT_NO_PRIVATE_KEY"),
    (-136, "ERR_PROXY_CERTIFICATE_INVALID"),
    (-137, "ERR_NAME_RESOLUTION_FAILED"),
    (-138, "ERR_NETWORK_ACCESS_DENIED"),
    (-139, "ERR_TEMPORARILY_THROTTLED"),
    (-141, "ERR_SSL_CLIENT_AUTH_SIGNATURE_FAILED"),
    (-142, "ERR_MSG_TOO_BIG"),
    (-145, "ERR_WS_PROTOCOL_ERROR"),
    (-147, "ERR_ADDRESS_IN_USE"),
    (-150, "ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN"),
    (-151, "ERR_CLIENT_AUTH_CERT_TYPE_UNSUPPORTED"),
    (-153, "ERR_SSL_DECRYPT_ERROR_ALERT"),
    (-154, "ERR_WS_THROTTLE_QUEUE_TOO_LARGE"),
    (-156, "ERR_SSL_SERVER_CERT_CHANGED"),
    (-159, "ERR_SSL_UNRECOGNIZED_NAME_ALERT"),
    (-160, "ERR_SOCKET_SET_RECEIVE_BUFFER_SIZE_ERROR"),
    (-161, "ERR_SOCKET_SET_SEND_BUFFER_SIZE_ERROR"),
    (-162, "ERR_SOCKET_RECEIVE_BUFFER_SIZE_UNCHANGEABLE"),
    (-163, "ERR_SOCKET_SEND_BUFFER_SIZE_UNCHANGEABLE"),
    (-164, "ERR_SSL_CLIENT_AUTH_CERT_BAD_FORMAT"),
    (-166, "ERR_ICANN_NAME_COLLISION"),
    (-167, "ERR_SSL_SERVER_CERT_BAD_FORMAT"),
    (-168, "ERR_CT_STH_PARSING_FAILED"),
    (-169, "ERR_CT_STH_INCOMPLETE"),
    (-170, "ERR_UNABLE_TO_REUSE_CONNECTION_FOR_PROXY_AUTH"),
    (-171, "ERR_CT_CONSISTENCY_PROOF_PARSING_FAILED"),
    (-172, "ERR_SSL_OBSOLETE_CIPHER"),
    (-173, "ERR_WS_UPGRADE"),
    (-174, "ERR_READ_IF_READY_NOT_IMPLEMENTED"),
    (-175, "ERR_NO_BUFFER_SPACE"),
    (-176, "ERR_SSL_CLIENT_AUTH_NO_COMMON_ALGORITHMS"),
    (-177, "ERR_EARLY_DATA_REJECTED"),
    (-178, "ERR_WRONG_VERSION_ON_EARLY_DATA"),
    (-179, "ERR_TLS13_DOWNGRADE_DETECTED"),
    (-180, "ERR_SSL_KEY_USAGE_INCOMPATIBLE"),
    (-181, "ERR_INVALID_ECH_CONFIG_LIST"),
    (-182, "ERR_ECH_NOT_NEGOTIATED"),
    (-183, "ERR_ECH_FALLBACK_CERTIFICATE_INVALID"),
    (-200, "ERR_CERT_COMMON_NAME_INVALID"),
    (-201, "ERR_CERT_DATE_INVALID"),
    (-202, "ERR_CERT_AUTHORITY_INVALID"),
    (-203, "ERR_CERT_CONTAINS_ERRORS"),
    (-204, "ERR_CERT_NO_REVOCATION_MECHANISM"),
    (-205, "ERR_CERT_UNABLE_TO_CHECK_REVOCATION"),
    (-206, "ERR_CERT_REVOKED"),
    (-207, "ERR_CERT_INVALID"),
    (-208, "ERR_CERT_WEAK_SIGNATURE_ALGORITHM"),
    (-210, "ERR_CERT_NON_UNIQUE_NAME"),
    (-211, "ERR_CERT_WEAK_KEY"),
    (-212, "ERR_CERT_NAME_CONSTRAINT_VIOLATION"),
    (-213, "ERR_CERT_VALIDITY_TOO_LONG"),
    (-214, "ERR_CERTIFICATE_TRANSPARENCY_REQUIRED"),
    (-217, "ERR_CERT_KNOWN_INTERCEPTION_BLOCKED"),
    (-219, "ERR_CERT_SELF_SIGNED_LOCAL_NETWORK"),
    (-300, "ERR_INVALID_URL"),
    (-301, "ERR_DISALLOWED_URL_SCHEME"),
    (-302, "ERR_UNKNOWN_URL_SCHEME"),
    (-303, "ERR_INVALID_REDIRECT"),
    (-310, "ERR_TOO_MANY_REDIRECTS"),
    (-311, "ERR_UNSAFE_REDIRECT"),
    (-312, "ERR_UNSAFE_PORT"),
    (-320, "ERR_INVALID_RESPONSE"),
    (-321, "ERR_INVALID_CHUNKED_ENCODING"),
    (-322, "ERR_METHOD_NOT_SUPPORTED"),
    (-323, "ERR_UNEXPECTED_PROXY_AUTH"),
    (-324, "ERR_EMPTY_RESPONSE"),
    (-325, "ERR_RESPONSE_HEADERS_TOO_BIG"),
    (-327, "ERR_PAC_SCRIPT_FAILED"),
    (-328, "ERR_REQUEST_RANGE_NOT_SATISFIABLE"),
    (-329, "ERR_MALFORMED_IDENTITY"),
    (-330, "ERR_CONTENT_DECODING_FAILED"),
    (-331, "ERR_NETWORK_IO_SUSPENDED"),
    (-334, "ERR_NO_SUPPORTED_PROXIES"),
    (-336, "ERR_INVALID_AUTH_CREDENTIALS"),
    (-337, "ERR_UNSUPPORTED_AUTH_SCHEME"),
    (-338, "ERR_ENCODING_DETECTION_FAILED"),
    (-339, "ERR_MISSING_AUTH_CREDENTIALS"),
    (-340, "ERR_UNEXPECTED_SECURITY_LIBRARY_STATUS"),
    (-341, "ERR_MISCONFIGURED_AUTH_ENVIRONMENT"),
    (-342, "ERR_UNDOCUMENTED_SECURITY_LIBRARY_STATUS"),
    (-343, "ERR_RESPONSE_BODY_TOO_BIG_TO_DRAIN"),
    (-344, "ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_LENGTH"),
    (-345, "ERR_INCOMPLETE_HTTP2_HEADERS"),
    (-346, "ERR_PAC_NOT_IN_DHCP"),
    (-347, "ERR_RESPONSE_HEADERS_MULTIPLE_CONTENT_DISPOSITION"),
    (-348, "ERR_RESPONSE_HEADERS_MULTIPLE_LOCATION"),
    (-349, "ERR_HTTP2_SERVER_REFUSED_STREAM"),
    (-350, "ERR_HTTP2_PING_FAILED"),
    (-352, "ERR_CONTENT_LENGTH_MISMATCH"),
    (-353, "ERR_INCOMPLETE_CHUNKED_ENCODING"),
    (-354, "ERR_QUIC_PROTOCOL_ERROR"),
    (-355, "ERR_RESPONSE_HEADERS_TRUNCATED"),
    (-356, "ERR_QUIC_HANDSHAKE_FAILED"),
    (-358, "ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY"),
    (-359, "ERR_HTTP2_FLOW_CONTROL_ERROR"),
    (-360, "ERR_HTTP2_FRAME_SIZE_ERROR"),
    (-361, "ERR_HTTP2_COMPRESSION_ERROR"),
    (-362, "ERR_PROXY_AUTH_REQUESTED_WITH_NO_CONNECTION"),
    (-363, "ERR_HTTP_1_1_REQUIRED"),
    (-364, "ERR_PROXY_HTTP_1_1_REQUIRED"),
    (-365, "ERR_PAC_SCRIPT_TERMINATED"),
    (-367, "ERR_INVALID_HTTP_RESPONSE"),
    (-368, "ERR_CONTENT_DECODING_INIT_FAILED"),
    (-369, "ERR_HTTP2_RST_STREAM_NO_ERROR_RECEIVED"),
    (-372, "ERR_TOO_MANY_RETRIES"),
    (-373, "ERR_HTTP2_STREAM_CLOSED"),
    (-377, "ERR_HTTP_RESPONSE_CODE_FAILURE"),
    (-378, "ERR_QUIC_CERT_ROOT_NOT_KNOWN"),
    (-379, "ERR_QUIC_GOAWAY_REQUEST_CAN_BE_RETRIED"),
    (-380, "ERR_TOO_MANY_ACCEPT_CH_RESTARTS"),
    (-381, "ERR_INCONSISTENT_IP_ADDRESS_SPACE"),
    (
        -382,
        "ERR_CACHED_IP_ADDRESS_SPACE_BLOCKED_BY_PRIVATE_NETWORK_ACCESS_POLICY",
    ),
    (-383, "ERR_BLOCKED_BY_LOCAL_NETWORK_ACCESS_CHECKS"),
    (-400, "ERR_CACHE_MISS"),
    (-401, "ERR_CACHE_READ_FAILURE"),
    (-402, "ERR_CACHE_WRITE_FAILURE"),
    (-403, "ERR_CACHE_OPERATION_NOT_SUPPORTED"),
    (-404, "ERR_CACHE_OPEN_FAILURE"),
    (-405, "ERR_CACHE_CREATE_FAILURE"),
    (-406, "ERR_CACHE_RACE"),
    (-407, "ERR_CACHE_CHECKSUM_READ_FAILURE"),
    (-408, "ERR_CACHE_CHECKSUM_MISMATCH"),
    (-409, "ERR_CACHE_LOCK_TIMEOUT"),
    (-410, "ERR_CACHE_AUTH_FAILURE_AFTER_READ"),
    (-411, "ERR_CACHE_ENTRY_NOT_SUITABLE"),
    (-412, "ERR_CACHE_DOOM_FAILURE"),
    (-413, "ERR_CACHE_OPEN_OR_CREATE_FAILURE"),
    (-501, "ERR_INSECURE_RESPONSE"),
    (-502, "ERR_NO_PRIVATE_KEY_FOR_CERT"),
    (-503, "ERR_ADD_USER_CERT_FAILED"),
    (-504, "ERR_INVALID_SIGNED_EXCHANGE"),
    (-505, "ERR_INVALID_WEB_BUNDLE"),
    (-506, "ERR_TRUST_TOKEN_OPERATION_FAILED"),
    (
        -507,
        "ERR_TRUST_TOKEN_OPERATION_SUCCESS_WITHOUT_SENDING_REQUEST",
    ),
    (-601, "ERR_FTP_FAILED"),
    (-602, "ERR_FTP_SERVICE_UNAVAILABLE"),
    (-603, "ERR_FTP_TRANSFER_ABORTED"),
    (-604, "ERR_FTP_FILE_BUSY"),
    (-605, "ERR_FTP_SYNTAX_ERROR"),
    (-606, "ERR_FTP_COMMAND_NOT_SUPPORTED"),
    (-607, "ERR_FTP_BAD_COMMAND_SEQUENCE"),
    (-701, "ERR_PKCS12_IMPORT_BAD_PASSWORD"),
    (-702, "ERR_PKCS12_IMPORT_FAILED"),
    (-703, "ERR_IMPORT_CA_CERT_NOT_CA"),
    (-704, "ERR_IMPORT_CERT_ALREADY_EXISTS"),
    (-705, "ERR_IMPORT_CA_CERT_FAILED"),
    (-706, "ERR_IMPORT_SERVER_CERT_FAILED"),
    (-707, "ERR_PKCS12_IMPORT_INVALID_MAC"),
    (-708, "ERR_PKCS12_IMPORT_INVALID_FILE"),
    (-709, "ERR_PKCS12_IMPORT_UNSUPPORTED"),
    (-710, "ERR_KEY_GENERATION_FAILED"),
    (-712, "ERR_PRIVATE_KEY_EXPORT_FAILED"),
    (-713, "ERR_SELF_SIGNED_CERT_GENERATION_FAILED"),
    (-714, "ERR_CERT_DATABASE_CHANGED"),
    (-716, "ERR_CERT_VERIFIER_CHANGED"),
    (-800, "ERR_DNS_MALFORMED_RESPONSE"),
    (-801, "ERR_DNS_SERVER_REQUIRES_TCP"),
    (-802, "ERR_DNS_SERVER_FAILED"),
    (-803, "ERR_DNS_TIMED_OUT"),
    (-804, "ERR_DNS_CACHE_MISS"),
    (-805, "ERR_DNS_SEARCH_EMPTY"),
    (-806, "ERR_DNS_SORT_ERROR"),
    (-808, "ERR_DNS_SECURE_RESOLVER_HOSTNAME_RESOLUTION_FAILED"),
    (-809, "ERR_DNS_NAME_HTTPS_ONLY"),
    (-810, "ERR_DNS_REQUEST_CANCELLED"),
    (-811, "ERR_DNS_NO_MATCHING_SUPPORTED_ALPN"),
    (-812, "ERR_DNS_SECURE_PROBE_RECORD_INVALID"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_say_their_names_and_domains_as_qt_does() {
        assert_eq!(name(-6), "net::ERR_FILE_NOT_FOUND");
        assert_eq!(domain(-6), 1);
        assert_eq!(name(-312), "net::ERR_UNSAFE_PORT");
        assert_eq!(domain(-312), 4);
        assert_eq!(name(-3), "net::ERR_ABORTED");
        assert_eq!(domain(-102), 2);
        assert_eq!(domain(-202), 3);
        assert_eq!(domain(-105), 2);
        assert_eq!(domain(-803), 6);
    }

    #[test]
    fn an_error_devtools_name_has_chromium_s_code() {
        let url = "http://localhost/a";
        for (reason, name_of_it) in [
            ("ConnectionRefused", "net::ERR_CONNECTION_REFUSED"),
            ("NameNotResolved", "net::ERR_NAME_NOT_RESOLVED"),
            ("InternetDisconnected", "net::ERR_INTERNET_DISCONNECTED"),
            ("TimedOut", "net::ERR_TIMED_OUT"),
        ] {
            let code = code_of_reason(reason, url).expect(reason);
            assert_eq!(name(code), name_of_it);
        }
        assert_eq!(code_of_reason("Failed", url), None);
        // A file that is not there has no name of its own.
        assert_eq!(
            code_of_reason("Failed", "file:///no/such/page.html"),
            Some(-6)
        );
        assert_eq!(code_of_reason("Failed", "file:///"), None);
    }
}
