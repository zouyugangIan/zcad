using System.Net;
using System.Net.Http.Json;
using AcadSharpService.Models;
using FluentAssertions;
using Microsoft.AspNetCore.Mvc.Testing;
using Xunit;

namespace AcadSharpService.IntegrationTests;

/// <summary>
/// Integration tests for Convert endpoints
/// </summary>
public class ConvertEndpointsTests : IClassFixture<WebApplicationFactory<Program>>
{
    private readonly HttpClient _client;

    public ConvertEndpointsTests(WebApplicationFactory<Program> factory)
    {
        _client = factory.CreateClient();
    }

    [Fact]
    public async Task HealthCheck_ReturnsOk()
    {
        // Act
        var response = await _client.GetAsync("/health");

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.OK);
    }

    [Fact]
    public async Task ReadyCheck_ReturnsOk()
    {
        // Act
        var response = await _client.GetAsync("/ready");

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.OK);
    }

    [Fact]
    public async Task Metrics_ReturnsPrometheusFormat()
    {
        // Act
        var response = await _client.GetAsync("/metrics");

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.OK);
        var content = await response.Content.ReadAsStringAsync();
        content.Should().Contain("# HELP");
    }

    [Fact]
    public async Task OpenApi_ReturnsSpec()
    {
        // Act
        var response = await _client.GetAsync("/openapi/v1.json");

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.OK);
        var content = await response.Content.ReadAsStringAsync();
        content.Should().Contain("ACadSharp Service API");
    }


    [Fact]
    public async Task ConvertDwg_WithoutFile_ReturnsBadRequest()
    {
        // Arrange
        using var content = new MultipartFormDataContent();
        content.Add(new StringContent("false"), "includeXrefs");
        content.Add(new StringContent("true"), "preserveXData");

        // Act
        var response = await _client.PostAsync("/api/v1/convert/dwg", content);

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.BadRequest);
    }

    [Fact]
    public async Task ConvertDxf_WithoutFile_ReturnsBadRequest()
    {
        // Arrange
        using var content = new MultipartFormDataContent();
        content.Add(new StringContent("true"), "preserveXData");

        // Act
        var response = await _client.PostAsync("/api/v1/convert/dxf", content);

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.BadRequest);
    }

    [Fact]
    public async Task GetJob_NonExistentJob_ReturnsNotFound()
    {
        // Act
        var response = await _client.GetAsync("/api/v1/jobs/non-existent-job-id");

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.NotFound);
    }

    [Fact]
    public async Task DeleteJob_NonExistentJob_ReturnsNotFound()
    {
        // Act
        var response = await _client.DeleteAsync("/api/v1/jobs/non-existent-job-id");

        // Assert
        response.StatusCode.Should().Be(HttpStatusCode.NotFound);
    }
}
