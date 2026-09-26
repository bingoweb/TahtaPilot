using System;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Threading;

namespace TahtaPilot.Desktop.Views;

public partial class TimerWindow : Window
{
    private readonly DispatcherTimer _timer;
    private TimeSpan _initialDuration = TimeSpan.FromMinutes(5);
    private TimeSpan _remaining = TimeSpan.FromMinutes(5);
    private bool _isRunning;

    public TimerWindow()
    {
        InitializeComponent();
        _timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        _timer.Tick += Timer_OnTick;
        Closed += (_, _) => _timer.Stop();
        UpdateDisplay();
    }

    public TimerWindow(TimeSpan duration) : this()
    {
        _initialDuration = NormalizeDuration(duration);
        _remaining = _initialDuration;
        StartTimer();
    }

    private void Timer_OnTick(object? sender, EventArgs e)
    {
        if (_remaining <= TimeSpan.FromSeconds(1))
        {
            _remaining = TimeSpan.Zero;
            _timer.Stop();
            _isRunning = false;
            UpdateDisplay();
            TimerStateText.Text = "SÜRE BİTTİ";
            TimerStateText.Foreground = Avalonia.Media.Brushes.Orange;
            PauseButton.Content = "Yeniden başlat";
            return;
        }

        _remaining -= TimeSpan.FromSeconds(1);
        UpdateDisplay();
    }

    private void Pause_OnClick(object? sender, RoutedEventArgs e)
    {
        if (_remaining <= TimeSpan.Zero)
        {
            _remaining = _initialDuration;
            StartTimer();
            return;
        }

        if (_isRunning)
        {
            _timer.Stop();
            _isRunning = false;
            PauseButton.Content = "Devam et";
            TimerStateText.Text = "Duraklatıldı";
            TimerStateText.Foreground = Avalonia.Media.Brushes.Gold;
        }
        else
        {
            StartTimer();
        }
    }

    private void AddMinute_OnClick(object? sender, RoutedEventArgs e)
    {
        _remaining = NormalizeDuration(_remaining + TimeSpan.FromMinutes(1));
        if (_initialDuration < _remaining)
        {
            _initialDuration = _remaining;
        }
        UpdateDisplay();
    }

    private void Reset_OnClick(object? sender, RoutedEventArgs e)
    {
        _remaining = _initialDuration;
        StartTimer();
    }

    private void Close_OnClick(object? sender, RoutedEventArgs e) => Close();

    private void StartTimer()
    {
        _timer.Start();
        _isRunning = true;
        PauseButton.Content = "Duraklat";
        TimerStateText.Text = "Çalışıyor";
        TimerStateText.Foreground = Avalonia.Media.Brushes.LightGreen;
        UpdateDisplay();
    }

    private void UpdateDisplay()
    {
        var totalMinutes = (int)_remaining.TotalMinutes;
        TimerText.Text = $"{totalMinutes:00}:{_remaining.Seconds:00}";
    }

    private static TimeSpan NormalizeDuration(TimeSpan duration)
    {
        if (duration < TimeSpan.FromSeconds(1))
        {
            return TimeSpan.FromSeconds(1);
        }

        return duration > TimeSpan.FromHours(2) ? TimeSpan.FromHours(2) : duration;
    }
}

