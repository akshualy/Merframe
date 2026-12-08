import { ScrollList } from "@/components/ui/scroll-list";

export function ReleaseNotesList({ changes }: { changes: string[] }) {
  return (
    <ScrollList className="list-disc pl-5 text-sm">
      {changes.map((change) => (
        <li key={change}>{change}</li>
      ))}
    </ScrollList>
  );
}
