# Retire the legacy evidence Worker

The **Evidence retirement** workflow removes the old demonstration service
after CI has moved to R2. It takes a protected inventory first. Its apply run
uses that inventory to check the exact Cloudflare account and resource
identities, stops the old Worker, empties its bucket, and records each deletion.

## Prepare the current main commit

1. Finish the protected [cutover](cutover.md) comparison with zero unexplained
   differences. Activate R2 and run the protected
   [manual ingestion recovery](../../docs/cicd/evidence-ingestion.md#recover-retained-inputs).
2. Install a released client that includes `operator retire-worker-store`
   through the committed [client pin](installation.md).
3. Disable **Evidence store demo** in GitHub Actions and let any outstanding
   runs finish. Keep its workflow file until the retirement receipt exists.
4. Add `.github/ci/evidence-retirement-proofs.json` on main with the successful
   protected run IDs, the disabled workflow's numeric ID, and the SHA-256
   digest of the current pin file. The following IDs and digest are examples.

   ```json
   {
     "schema_version": 1,
     "comparison_run_id": 101,
     "recovery_run_id": 102,
     "legacy_demo_workflow_id": 103,
     "release_pin_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
   }
   ```

5. Set `CLOUDFLARE_RETIREMENT_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` in the
   protected `evidence-operator` environment. Use a short-lived account-owned
   token with Workers Scripts Write, D1 Write, Workers R2 Storage Write, and
   Account API Tokens Write for this exact account. The client verifies the
   active token's policies and inventories the exact targets. The R2 Storage
   Write grant covers bucket and object deletion. [Cloudflare R2 API](https://developers.cloudflare.com/api/resources/r2/subresources/buckets/)

## Inspect, apply, and recover

Dispatch **Evidence retirement** on `main` with `operation=inventory` and
`expected-main` equal to its full SHA. The workflow retains `inventory.json`
and a receipt that binds the digest to that successful run and its attempt.
Review the IDs and fingerprints in the inventory. The restore-test service
must still be absent. The production bucket and the unrelated `rusty-biscuit`
D1 database must exist and keep their identities.

Dispatch `operation=apply` with the same `expected-main` and the numeric
`inventory-run-id` of that successful dispatch. Apply downloads the matching
attempt's inventory, verifies the receipt and current resources, rechecks
main, and journals each deletion. The only eligible account tokens are those
scoped exclusively to object access on the exact development bucket. A
shared token is preserved. The Worker deletion removes its rate-limit
bindings. Cloudflare also requires the bucket to have no outstanding
multipart uploads or event notifications before bucket deletion.

If a runner stops partway, inspect its partial journal and dispatch apply
again against the same inventory and main. An already absent legacy item is
safe to replay. A moved main requires a fresh inventory. A replaced resource
or altered ownership stops apply for investigation.

After a successful receipt, remove `EVIDENCE_STORE_ENDPOINT`, land the
tested service removal, revoke the temporary token, and handle the
user-owned tokens separately. Archive the old private acceptance repository
after verifying that it has no active references. Keep the receipts with
the rollout record.
