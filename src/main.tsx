// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Tooltip } from "@base-ui/react/tooltip";
import { MotionConfig } from "motion/react";
import { createRoot } from "react-dom/client";
import { App } from "@/app/App";
import "./styles/app.css";

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <MotionConfig reducedMotion="user">
      <Tooltip.Provider delay={500}>
        <App />
      </Tooltip.Provider>
    </MotionConfig>,
  );
