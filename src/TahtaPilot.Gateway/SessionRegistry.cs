using System.Security.Cryptography;
using TahtaPilot.Core;

namespace TahtaPilot.Gateway;

public sealed class SessionRegistry
{
    private readonly object _gate = new();
    private BoardSessionInfo? _current;

    public BoardSessionInfo GetOrCreate()
    {
        lock (_gate)
        {
            if (_current is { ExpiresAtUtc: var expiry } && expiry > DateTimeOffset.UtcNow.AddMinutes(1))
            {
                return _current;
            }

            _current = new BoardSessionInfo(
                Guid.NewGuid().ToString("N"),
                RandomNumberGenerator.GetInt32(100_000, 1_000_000).ToString(),
                SessionDefaults.SchoolName,
                SessionDefaults.BoardName,
                DateTimeOffset.UtcNow.AddMinutes(10));

            return _current;
        }
    }
}

