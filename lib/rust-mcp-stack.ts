import * as cdk from 'aws-cdk-lib';
import * as path from 'path';
import * as fs from 'fs';
import { execSync } from 'child_process';
import { Duration, DockerImage } from 'aws-cdk-lib';
import { Architecture, Code, Function as LambdaFunction, Runtime, FunctionUrl, FunctionUrlAuthType, HttpMethod } from 'aws-cdk-lib/aws-lambda';
import { Construct } from 'constructs';

export class RustMCPStack extends cdk.Stack {
  constructor(scope: Construct, id: string, props?: cdk.StackProps) {
    super(scope, id, props);

    // Inline Rust Lambda logic
    const projectDir = path.resolve('rust/mcp');
    if (!fs.existsSync(projectDir)) {
      throw new Error(`Rust project directory not found: ${projectDir}`);
    }

    const pkgName = readPackageName(projectDir);

    const code = Code.fromAsset(projectDir, {
      bundling: {
        image: DockerImage.fromRegistry('dummy'),
        local: {
          tryBundle: (outputDir: string) => {
            // Ensure toolchain is available
            try {
              execSync('which zig', { stdio: 'ignore' });
              execSync('cargo-zigbuild --version', { stdio: 'ignore' });
            } catch (err) {
              throw new Error(
                `Local bundling requires zig and cargo-zigbuild. Install zig and run: cargo install cargo-zigbuild. Error: ${err}`,
              );
            }

            // Build for Lambda ARM64 on AL2023 (glibc)
            execSync('cargo zigbuild --release --target aarch64-unknown-linux-gnu', {
              stdio: 'inherit',
              cwd: projectDir,
              env: process.env,
            });

            const builtBinary = path.join(projectDir, 'target', 'aarch64-unknown-linux-gnu', 'release', pkgName);
            if (!fs.existsSync(builtBinary)) {
              throw new Error(`Built binary not found at ${builtBinary}`);
            }

            const bootstrapPath = path.join(outputDir, 'bootstrap');
            fs.mkdirSync(outputDir, { recursive: true });
            fs.copyFileSync(builtBinary, bootstrapPath);
            fs.chmodSync(bootstrapPath, 0o755);

            return true;
          },
        },
      },
    });

    const mcpServer = new LambdaFunction(this, 'MCP-Server', {
      functionName: 'rust-mcp-server',
      runtime: Runtime.PROVIDED_AL2023,
      architecture: Architecture.ARM_64,
      handler: 'bootstrap',
      code,
      timeout: Duration.seconds(30),
    });

    // Add Lambda Function URL for HTTP access
    const functionUrl = new FunctionUrl(this, 'MCP-ServerUrl', {
      function: mcpServer,
      authType: FunctionUrlAuthType.NONE, // No authentication required
      cors: {
        allowedOrigins: ['*'],
        allowedMethods: [HttpMethod.GET, HttpMethod.POST, HttpMethod.PUT, HttpMethod.DELETE], // OPTIONS is handled automatically by AWS
        allowedHeaders: ['Content-Type', 'Authorization', 'X-Requested-With'],
        maxAge: Duration.hours(1), // Cache preflight response for 1 hour
      },
    });

    // Output the Function URL
    new cdk.CfnOutput(this, 'McpServerUrl', {
      value: functionUrl.url,
      description: 'MCP Server Function URL',
    });
  }
}

function readPackageName(projectDir: string): string {
  const cargoTomlPath = path.join(projectDir, 'Cargo.toml');
  if (!fs.existsSync(cargoTomlPath)) {
    throw new Error(`Cargo.toml not found in ${projectDir}`);
  }
  const content = fs.readFileSync(cargoTomlPath, 'utf8');
  const match = content.match(/name\s*=\s*"([^"]+)"/);
  if (!match) {
    throw new Error(`Unable to determine package name from Cargo.toml in ${projectDir}`);
  }
  return match[1];
}