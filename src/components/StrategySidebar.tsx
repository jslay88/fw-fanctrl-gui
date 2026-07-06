import { useState } from "react";
import {
  addStrategy,
  deleteStrategy,
  duplicateStrategy,
  renameStrategy,
  setDefaultStrategy,
  setDischargingStrategy,
  uniqueName,
} from "../lib/config";
import type { FanctrlConfig } from "../lib/types";
import { Button } from "./ui";

interface StrategySidebarProps {
  config: FanctrlConfig;
  selected: string;
  onSelect: (name: string) => void;
  onChange: (config: FanctrlConfig, selected?: string) => void;
  onError: (message: string) => void;
  /** App-level charging strategy; changes apply immediately. */
  chargingStrategy: string;
  onSetCharging: (name: string) => void;
  onImport: () => void;
  onExportSelected: () => void;
  onExportAll: () => void;
}

/** Strategy list with create/duplicate/rename/delete and role assignment. */
export function StrategySidebar({
  config,
  selected,
  onSelect,
  onChange,
  onError,
  chargingStrategy,
  onSetCharging,
  onImport,
  onExportSelected,
  onExportAll,
}: StrategySidebarProps) {
  const [renaming, setRenaming] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState("");

  const mutate = (operation: () => void) => {
    try {
      operation();
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    }
  };

  const handleAdd = () => {
    mutate(() => {
      const name = uniqueName(config, "new-strategy");
      onChange(addStrategy(config, name), name);
    });
  };

  const handleDuplicate = () => {
    mutate(() => {
      const name = uniqueName(config, `${selected}-copy`);
      onChange(duplicateStrategy(config, selected, name), name);
    });
  };

  const handleDelete = () => {
    mutate(() => {
      const remaining = Object.keys(config.strategies).filter((n) => n !== selected);
      onChange(deleteStrategy(config, selected), remaining[0]);
    });
  };

  const submitRename = () => {
    if (renaming === null) return;
    const next = renameValue.trim();
    setRenaming(null);
    if (next === "" || next === renaming) return;
    mutate(() => {
      onChange(renameStrategy(config, renaming, next), next);
    });
  };

  return (
    <div className="flex w-56 shrink-0 flex-col gap-3">
      <ul className="flex flex-col gap-1" aria-label="Strategies">
        {Object.keys(config.strategies).map((name) => (
          <li key={name}>
            {renaming === name ? (
              <input
                autoFocus
                aria-label="Rename strategy"
                className="w-full border-accent-500 dark:border-accent-500"
                value={renameValue}
                onChange={(e) => {
                  setRenameValue(e.target.value);
                }}
                onBlur={submitRename}
                onKeyDown={(e) => {
                  if (e.key === "Enter") submitRename();
                  if (e.key === "Escape") setRenaming(null);
                }}
              />
            ) : (
              <button
                type="button"
                onClick={() => {
                  onSelect(name);
                }}
                onDoubleClick={() => {
                  setRenaming(name);
                  setRenameValue(name);
                }}
                className={`flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-sm ${
                  name === selected
                    ? "bg-accent-600 text-white"
                    : "hover:bg-zinc-200 dark:hover:bg-zinc-800"
                }`}
              >
                <span className="truncate">{name}</span>
                <span className="ml-1 flex shrink-0 gap-1 text-xs opacity-80">
                  {config.defaultStrategy === name && <span title="Default strategy">D</span>}
                  {config.strategyOnDischarging === name && (
                    <span title="Discharging strategy">B</span>
                  )}
                  {chargingStrategy === name && <span title="Charging strategy">C</span>}
                </span>
              </button>
            )}
          </li>
        ))}
      </ul>

      <div className="grid grid-cols-2 gap-1.5">
        <Button onClick={handleAdd}>New</Button>
        <Button onClick={handleDuplicate}>Duplicate</Button>
        <Button
          onClick={() => {
            setRenaming(selected);
            setRenameValue(selected);
          }}
        >
          Rename
        </Button>
        <Button variant="danger" onClick={handleDelete}>
          Delete
        </Button>
      </div>

      <div className="flex flex-col gap-1.5">
        <Button
          disabled={config.defaultStrategy === selected}
          onClick={() => {
            mutate(() => {
              onChange(setDefaultStrategy(config, selected));
            });
          }}
        >
          Set as default
        </Button>
        <Button
          disabled={config.strategyOnDischarging === selected}
          onClick={() => {
            mutate(() => {
              onChange(setDischargingStrategy(config, selected));
            });
          }}
        >
          Set for battery
        </Button>
        <Button
          disabled={config.strategyOnDischarging === ""}
          onClick={() => {
            mutate(() => {
              onChange(setDischargingStrategy(config, ""));
            });
          }}
        >
          Clear battery strategy
        </Button>
        <Button
          disabled={chargingStrategy === selected}
          onClick={() => {
            onSetCharging(selected);
          }}
        >
          Set for charging
        </Button>
        <Button
          disabled={chargingStrategy === ""}
          onClick={() => {
            onSetCharging("");
          }}
        >
          Clear charging strategy
        </Button>
        <p className="text-xs text-zinc-500 dark:text-zinc-400">
          Charging assignment applies immediately; default and battery apply with the configuration.
        </p>
      </div>

      <div className="flex flex-col gap-1.5">
        <Button onClick={onImport}>Import...</Button>
        <Button onClick={onExportSelected}>Export selected</Button>
        <Button onClick={onExportAll}>Export all</Button>
        <p className="text-xs text-zinc-500 dark:text-zinc-400">
          Imports are added to the draft; apply the configuration to save them.
        </p>
      </div>
    </div>
  );
}
