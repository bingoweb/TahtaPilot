using System.Text.Json.Serialization;
using TahtaPilot.Gateway;

var builder = WebApplication.CreateBuilder(args);

builder.WebHost.UseUrls("http://0.0.0.0:7147");
builder.Services.AddSingleton<SessionRegistry>();
builder.Services.AddSignalR();
builder.Services.ConfigureHttpJsonOptions(options =>
    options.SerializerOptions.Converters.Add(new JsonStringEnumConverter()));
builder.Services.AddCors(options =>
{
    options.AddDefaultPolicy(policy => policy
        .SetIsOriginAllowed(_ => true)
        .AllowAnyHeader()
        .AllowAnyMethod()
        .AllowCredentials());
});

var app = builder.Build();
app.UseCors();

app.MapGet("/health", () => Results.Ok(new
{
    ok = true,
    product = "TahtaPilot",
    school = "Şahin Sevin İlkokulu",
    utc = DateTimeOffset.UtcNow,
}));

app.MapGet("/api/session", (SessionRegistry sessions) => Results.Ok(sessions.GetOrCreate()));
app.MapHub<BoardHub>("/hubs/board");

app.Run();

