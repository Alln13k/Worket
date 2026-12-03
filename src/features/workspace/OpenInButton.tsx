import { ChevronDown, Code2, Settings2 } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { Button } from "@/components/Button";
import { useMenu, type MenuEntry } from "@/components/Menu";
import { useOpenIn } from "./useOpenIn";

/** Split button: open the project in the preferred editor, or pick another. */
export function OpenInButton({
  projectId,
  primary,
}: {
  projectId: string;
  primary?: boolean;
}) {
  const { apps, preferred, openIn } = useOpenIn(projectId);
  const navigate = useNavigate();
  const menu = useMenu();

  if (apps.length === 0) {
    return (
      <Button icon={<Settings2 />} onClick={() => navigate("/settings#apps")}>
        Configurer un éditeur
      </Button>
    );
  }

  const items: MenuEntry[] = [
    { label: "Ouvrir le dossier dans", heading: true },
    ...apps.map((a) => ({
      label: a.available ? a.name : `${a.name} (introuvable)`,
      icon: <Code2 />,
      onSelect: () => openIn(a),
    })),
    "separator",
    {
      label: "Gérer les applications…",
      icon: <Settings2 />,
      onSelect: () => navigate("/settings#apps"),
    },
  ];

  return (
    <div className="split-btn">
      <Button
        variant={primary ? "primary" : "secondary"}
        icon={<Code2 />}
        disabled={!preferred}
        onClick={() => preferred && openIn(preferred)}
      >
        {preferred
          ? `Ouvrir dans ${preferred.name}`
          : "Aucun éditeur disponible"}
      </Button>
      <Button
        variant={primary ? "primary" : "secondary"}
        aria-label="Choisir une application"
        className="split-btn__more"
        onClick={(e) => menu.open(e.currentTarget, items)}
      >
        <ChevronDown />
      </Button>
      {menu.element}
    </div>
  );
}
