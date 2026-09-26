using System.Text.Json.Serialization;
using System.Net;
using TahtaPilot.Gateway;

var builder = WebApplication.CreateBuilder(args);

builder.WebHost.UseUrls("http://0.0.0.0:7147");
builder.Services.AddSingleton<SessionRegistry>();
builder.Services.AddSingleton<RelayBridgeState>();
builder.Services.Configure<RelayOptions>(builder.Configuration.GetSection(RelayOptions.SectionName));
builder.Services.AddHostedService<RelayBridgeService>();
builder.Services.AddSignalR();
builder.Services.ConfigureHttpJsonOptions(options =>
    options.SerializerOptions.Converters.Add(new JsonStringEnumConverter()));
builder.Services.AddCors(options =>
{
    options.AddDefaultPolicy(policy => policy
        .WithOrigins("http://127.0.0.1:5175", "http://localhost:5175")
        .AllowAnyHeader()
        .AllowAnyMethod()
        .AllowCredentials());
});

var app = builder.Build();
app.UseCors();
app.UseDefaultFiles();
app.UseStaticFiles();

app.MapGet("/health", () => Results.Ok(new
{
    ok = true,
    product = "TahtaPilot",
    school = "Şahin Sevin İlkokulu",
    utc = DateTimeOffset.UtcNow,
}));

app.MapGet("/api/board/session", (HttpContext context, SessionRegistry sessions) =>
{
    var remote = context.Connection.RemoteIpAddress;
    return remote is not null && IPAddress.IsLoopback(remote)
        ? Results.Ok(sessions.GetOrCreate())
        : Results.StatusCode(StatusCodes.Status403Forbidden);
});

app.MapGet("/api/board/relay", (
    HttpContext context,
    Microsoft.Extensions.Options.IOptionsMonitor<RelayOptions> relayOptions,
    RelayBridgeState relayState) =>
{
    var remote = context.Connection.RemoteIpAddress;
    return remote is not null && IPAddress.IsLoopback(remote)
        ? Results.Ok(relayState.Snapshot(relayOptions.CurrentValue))
        : Results.StatusCode(StatusCodes.Status403Forbidden);
});

app.MapGet("/api/pair/{sessionId}", (string sessionId, SessionRegistry sessions) =>
    sessions.TryGetBySessionId(sessionId, out var session) && session is not null
        ? Results.Ok(new
        {
            session.SessionId,
            session.SchoolName,
            session.BoardName,
            session.ExpiresAtUtc,
        })
        : Results.NotFound());

app.MapGet("/api/pair/code/{pairingCode}", (string pairingCode, SessionRegistry sessions) =>
    sessions.TryGetByPairingCode(pairingCode, out var session) && session is not null
        ? Results.Ok(new
        {
            session.SessionId,
            session.SchoolName,
            session.BoardName,
            session.ExpiresAtUtc,
        })
        : Results.NotFound());
app.MapHub<BoardHub>("/hubs/board");
app.MapFallbackToFile("index.html");

app.Run();

