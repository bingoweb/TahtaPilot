using Microsoft.AspNetCore.SignalR;
using TahtaPilot.Core;

namespace TahtaPilot.Gateway;

public sealed class BoardHub : Hub
{
    public Task JoinSession(string sessionId) =>
        Groups.AddToGroupAsync(Context.ConnectionId, sessionId);

    public Task SendCommand(string sessionId, RemoteCommand command) =>
        Clients.Group(sessionId).SendAsync(
            "command",
            command with { SentAtUtc = command.SentAtUtc ?? DateTimeOffset.UtcNow });
}

