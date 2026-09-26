using Microsoft.AspNetCore.SignalR;
using TahtaPilot.Core;

namespace TahtaPilot.Gateway;

public sealed class BoardHub : Hub
{
    private readonly SessionRegistry _sessions;

    public BoardHub(SessionRegistry sessions)
    {
        _sessions = sessions;
    }

    public Task JoinSession(string sessionId)
    {
        EnsureValidSession(sessionId);
        return Groups.AddToGroupAsync(Context.ConnectionId, sessionId);
    }

    public Task SendCommand(string sessionId, RemoteCommand command)
    {
        EnsureValidSession(sessionId);
        return Clients.Group(sessionId).SendAsync(
            "command",
            command with { SentAtUtc = command.SentAtUtc ?? DateTimeOffset.UtcNow });
    }

    private void EnsureValidSession(string sessionId)
    {
        if (!_sessions.TryGetBySessionId(sessionId, out _))
        {
            throw new HubException("Eşleştirme oturumu geçersiz veya süresi dolmuş.");
        }
    }
}

