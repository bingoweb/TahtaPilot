using System.Text.Json.Serialization;
using System.Net;
using System.Text.Json;
using Microsoft.AspNetCore.Http.Features;
using Microsoft.AspNetCore.SignalR;
using TahtaPilot.Core;
using TahtaPilot.Gateway;

var builder = WebApplication.CreateBuilder(args);

builder.WebHost.UseUrls("http://0.0.0.0:7147");
builder.WebHost.ConfigureKestrel(options => options.Limits.MaxRequestBodySize = 16 * 1024 * 1024);
builder.Services.AddSingleton<SessionRegistry>();
builder.Services.AddSingleton<RelayBridgeState>();
builder.Services.AddSingleton<ShareStorageService>();
builder.Services.AddHostedService(sp => sp.GetRequiredService<ShareStorageService>());
builder.Services.AddHttpClient("relay-transfer", client =>
{
    client.Timeout = TimeSpan.FromSeconds(30);
    client.DefaultRequestHeaders.UserAgent.ParseAdd("TahtaPilot-Gateway/0.1");
});
builder.Services.Configure<RelayOptions>(builder.Configuration.GetSection(RelayOptions.SectionName));
builder.Services.AddHostedService<RelayBridgeService>();
builder.Services.Configure<FormOptions>(options => options.MultipartBodyLengthLimit = 16 * 1024 * 1024);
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

app.MapPost("/api/share/file", async (
    HttpRequest request,
    SessionRegistry sessions,
    ShareStorageService storage,
    IHubContext<BoardHub> hub,
    CancellationToken cancellationToken) =>
{
    const long maxFileBytes = 15 * 1024 * 1024;
    var sessionId = request.Query["sessionId"].ToString();
    if (!sessions.TryGetBySessionId(sessionId, out _))
    {
        return Results.Unauthorized();
    }

    if (!request.HasFormContentType)
    {
        return Results.BadRequest(new { error = "multipart/form-data gerekli" });
    }

    var form = await request.ReadFormAsync(cancellationToken);
    var file = form.Files.GetFile("file");
    if (file is null || file.Length <= 0 || file.Length > maxFileBytes)
    {
        return Results.BadRequest(new { error = "Dosya boş veya 15 MB sınırını aşıyor" });
    }

    var extension = Path.GetExtension(file.FileName).ToLowerInvariant();
    var allowed = (file.ContentType.ToLowerInvariant(), extension) switch
    {
        ("image/jpeg", ".jpg" or ".jpeg") => true,
        ("image/png", ".png") => true,
        ("application/pdf", ".pdf") => true,
        _ => false,
    };

    if (!allowed)
    {
        return Results.BadRequest(new { error = "Yalnız JPEG, PNG ve PDF kabul edilir" });
    }

    var safeName = Path.GetFileName(file.FileName);
    await using var source = file.OpenReadStream();
    var info = await storage.SaveAsync(
        sessionId,
        source,
        extension,
        safeName,
        file.ContentType,
        maxFileBytes,
        cancellationToken);

    await hub.Clients.Group(sessionId).SendAsync(
        "command",
        new RemoteCommand(
            "share-content",
            JsonSerializer.Serialize(info, new JsonSerializerOptions(JsonSerializerDefaults.Web)),
            DateTimeOffset.UtcNow),
        cancellationToken);

    return Results.Ok(info);
});

app.MapPost("/api/share/link", async (
    ShareLinkRequest request,
    SessionRegistry sessions,
    IHubContext<BoardHub> hub,
    CancellationToken cancellationToken) =>
{
    if (!sessions.TryGetBySessionId(request.SessionId, out _))
    {
        return Results.Unauthorized();
    }

    if (request.Url.Length > 2048 ||
        !Uri.TryCreate(request.Url, UriKind.Absolute, out var uri) ||
        (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps))
    {
        return Results.BadRequest(new { error = "Geçerli bir http/https bağlantısı girin" });
    }

    await hub.Clients.Group(request.SessionId).SendAsync(
        "command",
        new RemoteCommand("share-link", uri.AbsoluteUri, DateTimeOffset.UtcNow),
        cancellationToken);

    return Results.Ok(new { ok = true });
});

app.MapGet("/share/{sessionId}/{id}", (
    string sessionId,
    string id,
    SessionRegistry sessions,
    ShareStorageService storage) =>
{
    if (!sessions.TryGetBySessionId(sessionId, out _) || !storage.TryGet(sessionId, id, out var share) || share is null)
    {
        return Results.NotFound();
    }

    return Results.File(
        share.FilePath,
        share.Info.ContentType,
        fileDownloadName: share.Info.DisplayName,
        enableRangeProcessing: true);
});
app.MapHub<BoardHub>("/hubs/board");
app.MapFallbackToFile("index.html");

app.Run();

