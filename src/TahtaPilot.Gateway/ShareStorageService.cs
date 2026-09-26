using System.Collections.Concurrent;
using TahtaPilot.Core;

namespace TahtaPilot.Gateway;

public sealed class ShareStorageService : BackgroundService
{
    private static readonly TimeSpan Lifetime = TimeSpan.FromMinutes(30);
    private readonly ConcurrentDictionary<string, StoredShare> _items = new(StringComparer.Ordinal);
    private readonly ILogger<ShareStorageService> _logger;
    private readonly string _root;

    public ShareStorageService(ILogger<ShareStorageService> logger)
    {
        _logger = logger;
        var stateDirectory = Environment.GetEnvironmentVariable("STATE_DIRECTORY");
        _root = !string.IsNullOrWhiteSpace(stateDirectory)
            ? Path.Combine(stateDirectory, "shares")
            : Path.Combine(Path.GetTempPath(), "tahtapilot", "shares");
        Directory.CreateDirectory(_root);
    }

    public async Task<SharedContentInfo> SaveAsync(
        string sessionId,
        Stream source,
        string extension,
        string displayName,
        string contentType,
        long maxBytes,
        CancellationToken cancellationToken)
    {
        var id = Guid.NewGuid().ToString("N");
        var fileName = id + extension;
        var filePath = Path.Combine(_root, fileName);

        try
        {
            await using var destination = new FileStream(
                filePath,
                FileMode.CreateNew,
                FileAccess.Write,
                FileShare.None,
                bufferSize: 64 * 1024,
                FileOptions.Asynchronous | FileOptions.SequentialScan);

            var buffer = new byte[64 * 1024];
            long total = 0;
            while (true)
            {
                var read = await source.ReadAsync(buffer, cancellationToken);
                if (read == 0)
                {
                    break;
                }

                total += read;
                if (total > maxBytes)
                {
                    throw new InvalidDataException($"Paylaşım dosyası {maxBytes} bayt sınırını aştı.");
                }

                await destination.WriteAsync(buffer.AsMemory(0, read), cancellationToken);
            }
        }
        catch
        {
            try
            {
                File.Delete(filePath);
            }
            catch
            {
                // Best effort cleanup of a partial transfer.
            }

            throw;
        }

        var expiresAt = DateTimeOffset.UtcNow.Add(Lifetime);
        var kind = contentType.StartsWith("image/", StringComparison.OrdinalIgnoreCase) ? "image" : "pdf";
        var info = new SharedContentInfo(
            kind,
            id,
            displayName,
            contentType,
            $"http://127.0.0.1:7147/share/{sessionId}/{id}",
            expiresAt);

        _items[id] = new StoredShare(sessionId, filePath, info);
        return info;
    }

    public bool TryGet(string sessionId, string id, out StoredShare? share)
    {
        if (_items.TryGetValue(id, out var item) &&
            item.SessionId == sessionId &&
            item.Info.ExpiresAtUtc > DateTimeOffset.UtcNow &&
            File.Exists(item.FilePath))
        {
            share = item;
            return true;
        }

        share = null;
        return false;
    }

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        while (!stoppingToken.IsCancellationRequested)
        {
            await Task.Delay(TimeSpan.FromMinutes(2), stoppingToken);
            CleanupExpired();
        }
    }

    private void CleanupExpired()
    {
        var now = DateTimeOffset.UtcNow;
        foreach (var pair in _items)
        {
            if (pair.Value.Info.ExpiresAtUtc > now || !_items.TryRemove(pair.Key, out var removed))
            {
                continue;
            }

            try
            {
                File.Delete(removed.FilePath);
            }
            catch (Exception ex)
            {
                _logger.LogDebug(ex, "Süresi dolan paylaşım dosyası silinemedi: {Path}", removed.FilePath);
            }
        }
    }

    public sealed record StoredShare(string SessionId, string FilePath, SharedContentInfo Info);
}

