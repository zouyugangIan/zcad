# 标准 .NET 10 构建
FROM mcr.microsoft.com/dotnet/sdk:10.0 AS build
WORKDIR /src

# 复制项目文件
COPY ["Directory.Build.props", "."]
COPY ["Directory.Packages.props", "."]
COPY ["src/AcadSharpService/AcadSharpService.csproj", "src/AcadSharpService/"]
COPY ["proto/", "proto/"]

# 还原依赖
RUN dotnet restore "src/AcadSharpService/AcadSharpService.csproj"

# 复制源代码
COPY src/ src/

# 构建
RUN dotnet build "src/AcadSharpService/AcadSharpService.csproj" -c Release -o /app/build

# 发布
FROM build AS publish
RUN dotnet publish "src/AcadSharpService/AcadSharpService.csproj" -c Release -o /app/publish /p:UseAppHost=false

# 运行时镜像
FROM mcr.microsoft.com/dotnet/aspnet:10.0 AS runtime
WORKDIR /app
COPY --from=publish /app/publish .

# 健康检查
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# 环境变量
ENV ASPNETCORE_URLS=http://+:8080
ENV ASPNETCORE_ENVIRONMENT=Production

EXPOSE 8080

ENTRYPOINT ["dotnet", "AcadSharpService.dll"]
