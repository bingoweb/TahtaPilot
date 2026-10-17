using System;
using System.Diagnostics;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Markup.Xaml;
using TahtaPilot.Desktop.ViewModels;
using TahtaPilot.Desktop.Views;
using TahtaPilot.Core;

namespace TahtaPilot.Desktop;

public partial class App : Application
{
    private MainWindow? _mainWindow;
    private ToolbarWindow? _toolbarWindow;
    private AttentionWindow? _attentionWindow;
    private TimerWindow? _timerWindow;
    private ScoreboardWindow? _scoreboardWindow;
    private MainViewModel? _viewModel;
    private bool _isExiting;

    public override void Initialize()
    {
        AvaloniaXamlLoader.Load(this);
    }

    public override void OnFrameworkInitializationCompleted()
    {
        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            desktop.ShutdownMode = ShutdownMode.OnExplicitShutdown;
            _viewModel = new MainViewModel();
            _mainWindow = new MainWindow
            {
                DataContext = _viewModel,
            };
            _toolbarWindow = new ToolbarWindow
            {
                DataContext = _viewModel,
            };

            _toolbarWindow.OpenPanelRequested += (_, _) => ShowPanel();
            _viewModel.SharedContentRequested += ShowSharedContent;
            _viewModel.AttentionRequested += ShowAttention;
            _viewModel.TimerRequested += ShowTimer;
            _viewModel.ScoreboardRequested += ShowScoreboard;
            _mainWindow.Closing += (_, args) =>
            {
                if (_isExiting)
                {
                    return;
                }

                args.Cancel = true;
                _mainWindow.Hide();
            };

            desktop.MainWindow = _mainWindow;

            _ = _viewModel.InitializeRemoteAsync();
            desktop.Exit += async (_, _) => await _viewModel.DisposeAsync();
        }

        base.OnFrameworkInitializationCompleted();
    }

    private void TrayIcon_OnClicked(object? sender, EventArgs e) => ShowPanel();

    private void ShowPanel_OnClick(object? sender, EventArgs e) => ShowPanel();

    private void ShowToolbar_OnClick(object? sender, EventArgs e)
    {
        if (_toolbarWindow is null)
        {
            return;
        }

        if (_toolbarWindow.IsVisible)
        {
            _toolbarWindow.Hide();
        }
        else
        {
            _toolbarWindow.Show();
            _toolbarWindow.Activate();
        }
    }

    private void Exit_OnClick(object? sender, EventArgs e)
    {
        _isExiting = true;
        _attentionWindow?.Close();
        _timerWindow?.Close();
        _scoreboardWindow?.Close();
        _toolbarWindow?.Close();
        _mainWindow?.Close();

        if (ApplicationLifetime is IClassicDesktopStyleApplicationLifetime desktop)
        {
            desktop.Shutdown();
        }
    }

    private void ShowPanel()
    {
        if (_mainWindow is null)
        {
            return;
        }

        _mainWindow.Show();
        _mainWindow.WindowState = WindowState.Maximized;
        _mainWindow.Activate();
    }

    private static void ShowSharedContent(SharedContentInfo info)
    {
        if (info.Kind == "image")
        {
            new SharedContentWindow(info).Show();
            return;
        }

        if (info.Kind is "pdf" or "link")
        {
            try
            {
                Process.Start(new ProcessStartInfo(info.Url) { UseShellExecute = true });
            }
            catch
            {
                // The main status surface already indicates what was requested.
            }
        }
    }

    private void ShowAttention(string message)
    {
        _attentionWindow?.Close();
        var window = new AttentionWindow(message);
        _attentionWindow = window;
        window.Closed += (_, _) =>
        {
            if (ReferenceEquals(_attentionWindow, window))
            {
                _attentionWindow = null;
            }
        };
        window.Show();
        window.Activate();
    }

    private void ShowTimer(TimeSpan duration)
    {
        _timerWindow?.Close();
        var window = new TimerWindow(duration);
        _timerWindow = window;
        window.Closed += (_, _) =>
        {
            if (ReferenceEquals(_timerWindow, window))
            {
                _timerWindow = null;
            }
        };
        window.Show();
        window.Activate();
    }

    private void ShowScoreboard()
    {
        if (_viewModel is null)
        {
            return;
        }

        if (_scoreboardWindow is { IsVisible: true })
        {
            _scoreboardWindow.Activate();
            return;
        }

        var window = new ScoreboardWindow
        {
            DataContext = _viewModel,
        };
        _scoreboardWindow = window;
        window.Closed += (_, _) =>
        {
            if (ReferenceEquals(_scoreboardWindow, window))
            {
                _scoreboardWindow = null;
            }
        };
        window.Show();
        window.Activate();
    }
}
