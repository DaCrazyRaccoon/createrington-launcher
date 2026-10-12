import { useEffect, useState, type FormEvent } from "react";
import {
  Button,
  Dialog,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  Input,
  Label,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";
import { isFailure } from "../lib/failure";
import { listInstances, type Instance } from "../lib/instances";
import { keepOpenOnTitleBar } from "../lib/titleBar";
import { DialogContent } from "./dialog";

const UNKNOWN_FAILURE = "The server could not be added.";

interface AddServerDialogProps {
  open: boolean;
  instance: Instance;
  onAdd: (instance: string, name: string, address: string) => Promise<void>;
  onClose: () => void;
}

export function AddServerDialog({
  open,
  instance,
  onAdd,
  onClose,
}: AddServerDialogProps) {
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [picked, setPicked] = useState(instance.id);
  const [instances, setInstances] = useState<Instance[]>([instance]);
  const [adding, setAdding] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    let stale = false;
    listInstances()
      .then((listed) => {
        if (!stale && listed.length > 0) setInstances(listed);
      })
      .catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [open]);

  function close() {
    setName("");
    setAddress("");
    setPicked(instance.id);
    setFailure(null);
    onClose();
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    if (adding || address.trim() === "") return;
    setAdding(true);
    setFailure(null);
    onAdd(picked, name, address)
      .then(close)
      .catch((error: unknown) =>
        setFailure(isFailure(error) ? error.message : UNKNOWN_FAILURE),
      )
      .finally(() => setAdding(false));
  }

  return (
    <Dialog open={open} onOpenChange={(next) => !next && close()}>
      <DialogContent className="text-sm" onInteractOutside={keepOpenOnTitleBar}>
        <form className="flex flex-col gap-4" onSubmit={submit}>
          <DialogHeader className="pr-6">
            <DialogTitle>Add a server</DialogTitle>
            <DialogDescription>
              The server is kept in the launcher. The game&apos;s own server
              list stays as it is.
            </DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-3">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="add-server-name">Name</Label>
              <Input
                id="add-server-name"
                value={name}
                placeholder="Server name"
                autoComplete="off"
                onChange={(event) => setName(event.target.value)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="add-server-address">Address</Label>
              <Input
                id="add-server-address"
                value={address}
                placeholder="mc.example.com"
                autoComplete="off"
                spellCheck={false}
                onChange={(event) => setAddress(event.target.value)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="add-server-modpack">Modpack</Label>
              <Select value={picked} onValueChange={setPicked}>
                <SelectTrigger id="add-server-modpack" className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {instances.map((listed) => (
                    <SelectItem key={listed.id} value={listed.id}>
                      {listed.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <p className="text-muted-foreground text-xs">
                Join starts this modpack and connects to the server.
              </p>
            </div>
          </div>
          {failure && <p className="text-destructive text-xs">{failure}</p>}
          <DialogFooter>
            <Button type="button" variant="outline" onClick={close}>
              Cancel
            </Button>
            <Button type="submit" disabled={adding || address.trim() === ""}>
              Add
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
