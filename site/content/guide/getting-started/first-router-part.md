+++
title = "Your first router part"
description = "Cut a sheet part with holding tabs from a DXF drawing, then V-carve a name."
weight = 5
+++

This walkthrough takes you from a 2D drawing to a router program: a sheet
cut-out held by tabs, followed by a V-carved name.

## 1. Set up the sheet and machine

1. Open **CamCraft** and load your router machine (for example **Tormach 24R**
   or **Sienci AltMill**).
2. On the **Stock** page, set a **Box** stock matching your sheet thickness and
   dimensions.
3. Import your 2D DXF profile onto the stock top.

## 2. Cut the outline with holding tabs

1. Add a **2D Contour** operation and pick the outer profile chain.
2. Select a flat endmill (for example `EM-0400-2FL`).
3. Enable **Tabs** and set the tab count, width, and height so the part stays
   held to the sheet at the bottom pass.
4. Click **Generate** and inspect the toolpath in the viewport.

## 3. V-carve the name

1. Insert single-line or outline text on the **Stock** page.
2. Add a **V-Carve** operation, select a V-bit tool, and pick the text
   chains.
3. Click **Generate**, then **Simulate** to check the cut before posting.

## 4. Post and air-cut

1. Click **Post** to write the G-code file for your router controller.
2. Always run a dry air-cut above the spoilboard before cutting material.
