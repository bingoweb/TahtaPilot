# TahtaPilot | Şahin Sevin

Şahin Sevin İlkokulu için geliştirilen Pardus ETAP odaklı akıllı sınıf kontrol sistemi.

## İlk dikey dilim

- Avalonia masaüstü kontrol paneli (`src/TahtaPilot.Desktop`)
- ASP.NET Core yerel gateway + SignalR (`src/TahtaPilot.Gateway`)
- Telefon tarayıcısı için React/Vite kumanda (`apps/mobile`)

## Teknoloji

- .NET 10 LTS
- Avalonia 12.1.x
- ASP.NET Core + SignalR
- React + TypeScript + Vite
- pnpm

## Geliştirme

```powershell
dotnet build TahtaPilot.slnx
pnpm install
pnpm mobile:build
```

Yerel gateway varsayılan olarak `http://127.0.0.1:7147` üzerinde çalışır. Mobil arayüzün canlı smoke testi için gateway ve Vite geliştirme sunucusu açıkken `pnpm mobile:smoke` kullanılabilir.

