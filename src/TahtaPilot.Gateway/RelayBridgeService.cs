using System.Net.WebSockets;
using System.Text;
using System.Text.Json;
using Microsoft.AspNetCore.SignalR;
using Microsoft.Extensions.Options;
using TahtaPilot.Core;

namespace TahtaPilot.Gateway;

public sealed class RelayBridgeService : BackgroundService
{
    private static readonly JsonSerializerOptions JsonOptions = new(JsonSerializerDefaults.Web);
    private readonly SessionRegistry _sessions;
    private readonly IHubContext<BoardHub> _hub;
    private readonly IOptionsMonitor<RelayOptions> _options;
    private readonly RelayBridgeState _state;
    private readonly ILogger<RelayBridgeService> _logger;

    public RelayBridgeService(
        SessionRegistry sessions,
        IHubContext<BoardHub> hub,
        IOptionsMonitor<RelayOptions> options,
        RelayBridgeState state,
        ILogger<RelayBridgeService> logger)
    {
        _sessions = sessions;
        _hub = hub;
        _options = options;
        _state = state;
        _logger = logger;
    }

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        while (!stoppingToken.IsCancellationRequested)
        {
            var options = _options.CurrentValue;
            if (!options.IsEnabled)
            {
                _state.SetDisconnected();
                await Task.Delay(TimeSpan.FromSeconds(15), stoppingToken);
                continue;
            }

            var session = _sessions.GetOrCreate();
            try
            {
                await RunRelaySessionAsync(options, session, stoppingToken);
            }
            catch (OperationCanceledException) when (stoppingToken.IsCancellationRequested)
            {
                break;
            }
            catch (Exception) when (stoppingToken.IsCancellationRequested)
            {
                break;
            }
            catch (Exception ex)
            {
                _state.SetDisconnected(ex.Message);
                _logger.LogWarning(ex, "Relay bağlantısı kesildi; yeniden bağlanılacak.");
            }

            await Task.Delay(TimeSpan.FromSeconds(2), stoppingToken);
        }
    }

    private async Task RunRelaySessionAsync(RelayOptions options, BoardSessionInfo session, CancellationToken stoppingToken)
    {
        using var socket = new ClientWebSocket();
        socket.Options.KeepAliveInterval = TimeSpan.FromSeconds(30);

        var relayUri = BuildRelayUri(options.BaseUrl!, session.SessionId);
        await socket.ConnectAsync(relayUri, stoppingToken);
        _state.SetConnected(session.SessionId);
        _logger.LogInformation("Relay bağlantısı kuruldu: {RelayUri}", relayUri.GetLeftPart(UriPartial.Authority));

        await SendJsonAsync(socket, new
        {
            kind = "board-status",
            payload = new { online = true, boardName = session.BoardName },
        }, stoppingToken);

        using var sessionLifetime = CancellationTokenSource.CreateLinkedTokenSource(stoppingToken);
        var remaining = session.ExpiresAtUtc - DateTimeOffset.UtcNow;
        if (remaining > TimeSpan.Zero)
        {
            sessionLifetime.CancelAfter(remaining);
        }

        try
        {
            while (socket.State == WebSocketState.Open && !sessionLifetime.IsCancellationRequested)
            {
                var json = await ReceiveTextAsync(socket, sessionLifetime.Token);
                if (json is null)
                {
                    break;
                }

                var envelope = JsonSerializer.Deserialize<RelayEnvelope>(json, JsonOptions);
                if (envelope?.Kind != "command" || envelope.Command is null)
                {
                    continue;
                }

                var remoteCommand = new RemoteCommand(
                    envelope.Command.Type,
                    envelope.Command.Payload,
                    DateTimeOffset.UtcNow);

                await _hub.Clients.Group(session.SessionId)
                    .SendAsync("command", remoteCommand, sessionLifetime.Token);

                await SendJsonAsync(socket, new
                {
                    kind = "ack",
                    requestId = envelope.RequestId,
                    payload = new { accepted = true },
                }, sessionLifetime.Token);
            }
        }
        finally
        {
            _state.SetDisconnected();
            if (socket.State == WebSocketState.Open)
            {
                await socket.CloseAsync(WebSocketCloseStatus.NormalClosure, "Session ended", CancellationToken.None);
            }
        }
    }

    private static Uri BuildRelayUri(string baseUrl, string sessionId)
    {
        var builder = new UriBuilder(baseUrl.TrimEnd('/'))
        {
            Scheme = baseUrl.StartsWith("https://", StringComparison.OrdinalIgnoreCase) ? "wss" : "ws",
            Path = $"relay/{sessionId}",
            Query = "role=board&protocol=1",
        };

        return builder.Uri;
    }

    private static async Task<string?> ReceiveTextAsync(ClientWebSocket socket, CancellationToken cancellationToken)
    {
        var buffer = new byte[16 * 1024];
        using var stream = new MemoryStream();

        while (true)
        {
            var result = await socket.ReceiveAsync(buffer, cancellationToken);
            if (result.MessageType == WebSocketMessageType.Close)
            {
                return null;
            }

            if (result.MessageType != WebSocketMessageType.Text)
            {
                continue;
            }

            stream.Write(buffer, 0, result.Count);
            if (stream.Length > 32 * 1024)
            {
                throw new InvalidDataException("Relay mesajı boyut sınırını aştı.");
            }

            if (result.EndOfMessage)
            {
                return Encoding.UTF8.GetString(stream.ToArray());
            }
        }
    }

    private static Task SendJsonAsync(ClientWebSocket socket, object value, CancellationToken cancellationToken)
    {
        var bytes = JsonSerializer.SerializeToUtf8Bytes(value, JsonOptions);
        return socket.SendAsync(bytes, WebSocketMessageType.Text, true, cancellationToken);
    }

    private sealed record RelayEnvelope(string Kind, string? RequestId, RelayCommandEnvelope? Command);
    private sealed record RelayCommandEnvelope(string Type, string? Payload);
}

