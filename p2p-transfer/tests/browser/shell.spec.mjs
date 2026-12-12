import { expect, test } from "playwright/test";

for (const path of ["/", "/diags"]) {
    for (const colorScheme of ["light", "dark"]) {
        test(`${path} starts in ${colorScheme} mode`, async ({ page }) => {
            const errors = [];
            page.on("pageerror", error => errors.push(error.message));
            await page.emulateMedia({ colorScheme });

            const response = await page.goto(path);
            expect(response?.ok()).toBe(true);
            // TODO(#68): At Dioxus cutover, replace both egui checks with a
            // visible element rendered by the active route after wasm startup.
            // egui removes the loading text after startup succeeds.
            await expect(page.locator("#loading_text")).toHaveCount(0, { timeout: 20_000 });
            await expect(page.locator("#the_canvas_id")).toBeVisible();
            expect(errors).toEqual([]);
        });
    }
}
