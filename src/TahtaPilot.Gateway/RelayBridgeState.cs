using TahtaPilot.Core;

namespace TahtaPilot.Gateway;

public sealed class RelayBridgeState
{
    private readonly object _gate = new();
    private bool _connected;
    private string? _roomId;
    private string? _lastError;

    public void SetConnected(string roomId)
    {
        lock (_gate)
        {
            _connected = true;
            _roomId = roomId;
            _lastError = null;
        }
    }

    public void SetDisconnected(string? error = null)
    {
        lock (_gate)
        {
            _connected = false;
            _lastError = error;
        }
    }

    public RelayStatusInfo Snapshot(RelayOptions options)
    {
        lock (_gate)
        {
            return new RelayStatusInfo(
                options.IsEnabled,
                _connected,
                options.BaseUrl?.TrimEnd('/'),
                _roomId,
                _lastError);
        }
    }
}

