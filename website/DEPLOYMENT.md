# Website deployment

The public website at [handdown.dev](https://handdown.dev) uses the static Astro build, a private S3 bucket, CloudFront with Origin Access Control, the CloudFront Free plan, and the existing Route 53 hosted zone. The ACM certificate is in US East (N. Virginia) and covers both the apex and www. The CloudFront Function redirects www to the apex and resolves directory routes. S3 versions remain available for 30 days after replacement.

## Infrastructure

`infra/hosting.json` defines the CloudFormation stack `handdown-website` in `us-east-1`. Supply the existing public hosted zone ID and the issued certificate ARN. The initial stack uses `EnablePublicDns=false` so the first upload can be verified through the distribution domain. Set it to `true` after verification to create the apex and www A/AAAA aliases.

The stack creates an IAM OIDC provider for GitHub Actions. In an account with an existing GitHub provider, reuse it through a template adjustment. The deployment role is scoped to the website bucket and distribution. Its trust policy is limited to the `WayneWu1017/handdown` repository's `website-production` environment. Configure that environment to allow deployments from the `main` branch only.

## Continuous deployment

The **Website** GitHub Actions workflow checks the datasets, report pairs, edge routing and browser tests. It builds and uploads an artifact on relevant PRs and main commits. Only a successful main build can publish with the production environment's temporary OIDC credentials.

Set the following GitHub environment variables using the CloudFormation outputs.

| Variable | Stack output |
| --- | --- |
| WEBSITE_BUCKET | BucketName |
| WEBSITE_DISTRIBUTION_ID | DistributionId |
| WEBSITE_CDN_HOST | DistributionDomain |
| WEBSITE_DEPLOY_ROLE_ARN | DeploymentRoleArn |

Publishing uploads hashed assets first, then other assets, then HTML. Old hashed assets remain accessible so cached pages continue working. It invalidates the CloudFront cache and checks both languages and the 404 response. GitHub stores the build artifact for 14 days.

To redeploy, run the Website workflow on main. For a rollback after a bad change, revert it on main and let the workflow build and publish the corrected revision. S3 object versions also allow recovery of overwritten and deleted files. The Free plan includes usage allowances. S3 requests and storage beyond included credits and optional services may accrue charges.

See the [CloudFront plan documentation](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/flat-rate-pricing-plan.html).
