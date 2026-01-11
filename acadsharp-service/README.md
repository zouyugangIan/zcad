# ACadSharp Service

基于 .NET 10 的高性能 DWG/DXF 文件转换微服务，为 Hy-CAD 云端应用提供 AutoCAD 文件读写能力。

## 特性

- 🚀 **高性能**: Native AOT 编译，<100ms 冷启动
- 📁 **完整支持**: DWG R13-R2018+, DXF ASCII/Binary
- 🔄 **双向转换**: ACadSharp ↔ HyCad JSON
- 📊 **可观测性**: OpenTelemetry 追踪和指标
- 🐳 **云原生**: Docker/Kubernetes 部署就绪

## 快速开始

### 前置条件

- .NET 10 SDK
- Docker (可选)

### 本地运行

```bash
# 还原依赖
dotnet restore

# 运行服务
dotnet run --project src/AcadSharpService

# 服务将在 http://localhost:5000 启动
```

### Docker 运行

```bash
# 构建镜像
docker build -t acadsharp-service .

# 运行容器
docker run -p 8080:8080 acadsharp-service

# 或使用 docker-compose
docker-compose up
```

## API 端点

| 方法 | 端点 | 描述 |
|------|------|------|
| POST | `/api/v1/convert/dwg` | 转换 DWG 文件为 HyCad JSON |
| POST | `/api/v1/convert/dxf` | 转换 DXF 文件为 HyCad JSON |
| POST | `/api/v1/export/dwg` | 导出 HyCad JSON 为 DWG 文件 |
| POST | `/api/v1/export/dxf` | 导出 HyCad JSON 为 DXF 文件 |
| GET | `/api/v1/jobs/{jobId}` | 查询异步任务状态 |
| DELETE | `/api/v1/jobs/{jobId}` | 取消异步任务 |
| GET | `/health` | 健康检查 |
| GET | `/ready` | 就绪检查 |
| GET | `/metrics` | Prometheus 指标 |
| GET | `/scalar/v1` | API 文档 (Scalar UI) |

## 使用示例

### 转换 DWG 文件

```bash
curl -X POST http://localhost:8080/api/v1/convert/dwg \
  -F "file=@drawing.dwg" \
  -F "includeXrefs=false" \
  -F "preserveXData=true"
```

### 导出为 DWG

```bash
curl -X POST http://localhost:8080/api/v1/export/dwg \
  -H "Content-Type: application/json" \
  -d '{
    "document": { ... },
    "targetVersion": "AC1032",
    "compressOutput": true
  }' \
  --output exported.dwg
```

## 配置

通过环境变量或 `appsettings.json` 配置:

| 配置项 | 默认值 | 描述 |
|--------|--------|------|
| `FileUpload:MaxFileSizeMB` | 200 | 最大上传文件大小 |
| `Conversion:AsyncThresholdMB` | 10 | 异步处理阈值 |
| `Conversion:TimeoutSeconds` | 300 | 转换超时时间 |
| `RateLimiting:PermitLimit` | 100 | 每分钟请求限制 |

## 开发

### 运行测试

```bash
# 运行所有测试
dotnet test

# 运行单元测试
dotnet test tests/AcadSharpService.UnitTests

# 运行属性测试
dotnet test tests/AcadSharpService.PropertyTests
```

### 构建 Native AOT

```bash
dotnet publish src/AcadSharpService -c Release -r linux-x64 --self-contained -p:PublishAot=true
```

## 支持的实体类型

- ✅ Line (直线)
- ✅ Circle (圆)
- ✅ Arc (圆弧)
- ✅ Polyline (多段线)
- ✅ Ellipse (椭圆)
- ✅ Text (单行文本)
- ✅ MText (多行文本)
- ✅ Point (点)
- ✅ Spline (样条曲线)
- ✅ Hatch (填充)
- ✅ Dimension (标注)
- ✅ Insert (块引用)
- ✅ Solid (实体填充)
- ✅ Leader (引线)

## 许可证

MIT License
