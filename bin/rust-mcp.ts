#!/usr/bin/env node
import * as cdk from 'aws-cdk-lib';
import { RustMCPStack } from '../lib/rust-mcp-stack';

const app = new cdk.App();
new RustMCPStack(app, 'RustMCPStack', {
  env: {
    account: process.env.CDK_DEFAULT_ACCOUNT,
    region: process.env.CDK_DEFAULT_REGION,
  },
});