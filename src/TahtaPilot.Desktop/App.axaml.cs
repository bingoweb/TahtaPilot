using System;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.ApplicationLifetimes;
using Avalonia.Markup.Xaml;
using TahtaPilot.Desktop.ViewModels;
using TahtaPilot.Desktop.Views;

namespace TahtaPilot.Desktop;

public partial class App : Application
{
    private MainWindow? _mainWindow;
    private ToolbarWindow? _toolbarWindow;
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
}
